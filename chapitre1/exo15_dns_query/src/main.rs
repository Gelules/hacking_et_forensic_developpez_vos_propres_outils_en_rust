use hickory_resolver::config::{NameServerConfig, ResolveHosts, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::rr::RecordType::{
    self, A, AAAA, CAA, CNAME, MX, NS, PTR, SOA, SRV, TXT,
};
use hickory_resolver::proto::rr::{Name, RData, Record};
use hickory_resolver::system_conf::read_system_conf;
use hickory_resolver::TokioResolver;
use std::collections::VecDeque;
use std::env;
use std::error::Error;
use std::time::Instant;

/// CNAME vient en premier : un alias n'a aucun autre enregistrement (RFC 1034, 3.6.2).
/// A vient ensuite : le serveur qui échoue sur les deux et ne donne rien d'autre est écarté.
const TYPES: [RecordType; 10] = [CNAME, A, AAAA, SOA, NS, MX, PTR, SRV, TXT, CAA];

/// Interroge le premier serveur qui répond, dans l'ordre de la liste : confiée entière à
/// hickory, elle serait abandonnée au premier refus.
/// Demande chaque type à part, car beaucoup de serveurs refusent ANY (RFC 8482), et l'un après
/// l'autre : un serveur qui limite son débit perd une partie des questions posées ensemble.
/// Dès qu'une réponse tarde plus d'une seconde, les questions restantes partent quand même ensemble.
/// Rend les enregistrements trouvés et les types restés sans réponse.
async fn interroger(
    serveurs: &[NameServerConfig],
    nom: &Name,
) -> Result<(Vec<Record>, Vec<String>), Box<dyn Error>> {
    for serveur in serveurs {
        let config = ResolverConfig::from_name_servers(vec![serveur.clone()]);
        let mut constructeur =
            TokioResolver::builder_with_config(config, TokioRuntimeProvider::default());
        let options = constructeur.options_mut();
        // /etc/hosts n'est pas le DNS.
        options.use_hosts_file = ResolveHosts::Never;
        // Une question sans réponse est abandonnée après 5 s au lieu de 15.
        options.attempts = 0;
        let resolveur = constructeur.build()?;
        let poser = |&genre: &RecordType| {
            let (resolveur, nom) = (resolveur.clone(), nom.clone());
            tokio::spawn(async move { resolveur.lookup(nom, genre).await })
        };

        let (mut trouves, mut echecs) = (Vec::new(), Vec::new());
        let mut posees = VecDeque::new();
        for (i, genre) in TYPES.iter().enumerate() {
            let debut = Instant::now();
            let question = posees.pop_front().unwrap_or_else(|| poser(genre));
            match question.await? {
                Ok(reponse) => trouves.extend_from_slice(reponse.answers()),
                Err(e) if e.is_no_records_found() => {}
                Err(e) => echecs.push(format!("{genre}: {e}")),
            }
            if *genre == CNAME && !trouves.is_empty() {
                break;
            }
            if posees.is_empty() && debut.elapsed().as_secs() >= 1 {
                posees.extend(TYPES[i + 1..].iter().map(poser));
            }
        }
        if trouves.is_empty() && echecs.get(1).is_some_and(|echec| echec.starts_with("A: ")) {
            eprintln!("Serveur {} écarté: {}", serveur.ip, echecs[0]);
            continue;
        }
        return Ok((trouves, echecs));
    }
    Err("aucun serveur DNS utilisable".into())
}

fn ligne(enregistrement: &Record) -> String {
    let donnee = match &enregistrement.data {
        // Un TXT contient des octets quelconques : les échapper n'en perd aucun.
        RData::TXT(txt) => txt
            .txt_data
            .iter()
            .map(|chaine| format!("\"{}\"", chaine.escape_ascii()))
            .collect::<Vec<_>>()
            .join(" ")
            .replace("\\'", "'"),
        autre => autre.to_string(),
    };
    format!("{:<5} {donnee}", enregistrement.record_type().to_string())
}

async fn chercher(host: &str, serveurs: &[NameServerConfig]) -> Result<(), Box<dyn Error>> {
    let nom: Name = host.parse()?;
    let (trouves, echecs) = interroger(serveurs, &nom).await?;
    for enregistrement in &trouves {
        println!("{}", ligne(enregistrement));
    }
    if !echecs.is_empty() {
        return Err(format!("résultat incomplet, {}", echecs.join(", ")).into());
    }
    if trouves.is_empty() {
        return Err(format!("rien trouvé pour {nom}").into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let host = env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    let resultat = match read_system_conf() {
        Ok((config, _)) => chercher(&host, config.name_servers()).await,
        Err(e) => Err(e.into()),
    };
    if let Err(e) = resultat {
        eprintln!("Erreur DNS: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_resolver::proto::op::{Message, OpCode, ResponseCode};
    use hickory_resolver::proto::rr::rdata::TXT;
    use std::net::UdpSocket;
    use std::thread;
    use std::time::Duration;

    /// Questions qui mettent les faux serveurs en panne.
    const PANNES: [(&str, RecordType); 5] = [
        ("panne.exemple.test.", RecordType::CNAME),
        ("panne.exemple.test.", RecordType::SOA),
        ("perdu.exemple.test.", RecordType::A),
        ("11.2.0.192.in-addr.arpa.", RecordType::CNAME),
        ("11.2.0.192.in-addr.arpa.", RecordType::A),
    ];

    /// Lance un faux serveur DNS sur 127.0.0.1, qui répond d'après `zone` ; sans zone il refuse tout.
    fn faux_serveur(zone: Vec<Record>) -> NameServerConfig {
        let prise = UdpSocket::bind("127.0.0.1:0").unwrap();
        let adresse = prise.local_addr().unwrap();
        thread::spawn(move || loop {
            let mut tampon = [0; 512];
            let (taille, client) = prise.recv_from(&mut tampon).unwrap();
            let demande = Message::from_vec(&tampon[..taille]).unwrap();
            let question = demande.queries[0].clone();
            let genre = question.query_type();
            let nom = question.name().to_string();
            let mut reponse = Message::response(demande.id, OpCode::Query);
            if zone.is_empty() {
                reponse.metadata.response_code = ResponseCode::Refused;
            } else if PANNES.contains(&(nom.as_str(), genre)) {
                reponse.metadata.response_code = ResponseCode::ServFail;
            } else if nom == "muet.exemple.test." && genre != RecordType::TXT {
                continue;
            } else if nom == "debit.exemple.test." {
                // Comme un serveur qui limite son débit, jette les questions arrivées ensemble, sauf une.
                thread::sleep(Duration::from_millis(50));
                prise.set_nonblocking(true).unwrap();
                while prise.recv_from(&mut tampon).is_ok() {}
                prise.set_nonblocking(false).unwrap();
            }
            // Un alias est rendu quel que soit le type demandé.
            let types = [genre, RecordType::CNAME];
            let connus = zone.iter().filter(|r| r.name == *question.name());
            reponse.add_answers(connus.filter(|r| types.contains(&r.record_type())).cloned());
            reponse.add_query(question);
            let (prise, reponse) = (prise.try_clone().unwrap(), reponse.to_vec().unwrap());
            let retard = Duration::from_millis(if nom == "lent.exemple.test." { 1100 } else { 0 });
            thread::spawn(move || {
                thread::sleep(retard);
                prise.send_to(&reponse, client).unwrap();
            });
        });

        let mut serveur = NameServerConfig::udp_and_tcp(adresse.ip());
        for connexion in &mut serveur.connections {
            connexion.port = adresse.port();
        }
        serveur
    }

    fn enregistrement(nom: &str, genre: RecordType, donnee: &str) -> Record {
        let donnee = RData::try_from_str(genre, donnee).unwrap();
        Record::from_rdata(nom.parse().unwrap(), 60, donnee)
    }

    fn zone() -> Vec<Record> {
        let soa = "ns1.exemple.test. admin.exemple.test. 7 3600 600 86400 60";
        let txt = TXT::try_new([&b"l'\xe9t\xe9"[..], b"suite"].into_iter()).unwrap();
        vec![
            enregistrement("exemple.test.", RecordType::SOA, soa),
            enregistrement("exemple.test.", RecordType::NS, "ns1.exemple.test."),
            enregistrement("exemple.test.", RecordType::A, "192.0.2.10"),
            enregistrement("exemple.test.", RecordType::AAAA, "2001:db8::10"),
            enregistrement("exemple.test.", RecordType::MX, "10 mail.exemple.test."),
            enregistrement("exemple.test.", RecordType::SRV, "0 100 389 dc.test."),
            Record::from_rdata("exemple.test.".parse().unwrap(), 60, RData::TXT(txt)),
            enregistrement("exemple.test.", RecordType::CAA, r#"0 issue "ca.test""#),
            enregistrement("www.exemple.test.", RecordType::CNAME, "exemple.test."),
            enregistrement("panne.exemple.test.", RecordType::A, "192.0.2.12"),
            enregistrement("perdu.exemple.test.", RecordType::CNAME, "mort.test."),
            enregistrement("10.2.0.192.in-addr.arpa.", RecordType::PTR, "exemple.test."),
            enregistrement("11.2.0.192.in-addr.arpa.", RecordType::PTR, "poste.test."),
            enregistrement("debit.exemple.test.", RecordType::TXT, "complet"),
            enregistrement("muet.exemple.test.", RecordType::TXT, "reste"),
            enregistrement("lent.exemple.test.", RecordType::TXT, "tard"),
        ]
    }

    /// Relevé de `nom` avec deux serveurs, dont le premier refuse tout.
    async fn lignes(nom: &str) -> (Vec<String>, Vec<String>) {
        let serveurs = [faux_serveur(Vec::new()), faux_serveur(zone())];
        let nom = nom.parse().unwrap();
        let (trouves, echecs) = interroger(&serveurs, &nom).await.unwrap();
        (trouves.iter().map(ligne).collect(), echecs)
    }

    #[tokio::test]
    async fn tous_les_types_du_nom() {
        let (lignes, echecs) = lignes("exemple.test.").await;
        assert_eq!(
            lignes,
            [
                "A     192.0.2.10",
                "AAAA  2001:db8::10",
                "SOA   ns1.exemple.test. admin.exemple.test. 7 3600 600 86400 60",
                "NS    ns1.exemple.test.",
                "MX    10 mail.exemple.test.",
                "SRV   0 100 389 dc.test.",
                r#"TXT   "l'\xe9t\xe9" "suite""#,
                r#"CAA   0 issue "ca.test""#,
            ]
        );
        assert!(echecs.is_empty());
    }

    #[tokio::test]
    async fn alias_et_nom_inverse() {
        let alias = lignes("www.exemple.test.").await;
        assert_eq!(alias, (vec!["CNAME exemple.test.".into()], vec![]));
        let inverse = lignes("10.2.0.192.in-addr.arpa.").await;
        assert_eq!(inverse, (vec!["PTR   exemple.test.".into()], vec![]));
    }

    #[tokio::test]
    async fn alias_vers_un_domaine_mort() {
        let alias = lignes("perdu.exemple.test.").await;
        assert_eq!(alias, (vec!["CNAME mort.test.".into()], vec![]));
    }

    #[tokio::test]
    async fn panne_sur_un_type_signalee() {
        let (lignes, echecs) = lignes("panne.exemple.test.").await;
        assert_eq!(lignes, ["A     192.0.2.12"]);
        assert!(echecs.len() == 2 && echecs[0].starts_with("CNAME: "));
        let serveurs = [faux_serveur(zone())];
        assert!(chercher("panne.exemple.test", &serveurs).await.is_err());
        assert!(chercher("exemple.test", &serveurs).await.is_ok());
    }

    /// Comme dnsmasq hors ligne, qui connaît le nom d'une adresse locale et refuse les autres questions.
    #[tokio::test]
    async fn nom_inverse_malgre_les_refus() {
        let (lignes, echecs) = lignes("11.2.0.192.in-addr.arpa.").await;
        assert_eq!(lignes, ["PTR   poste.test."]);
        assert_eq!(echecs.len(), 2);
    }

    /// Comme une box coupée d'Internet, qui ne répond que pour ce qu'elle connaît.
    #[tokio::test]
    #[ignore = "dure 10 s"]
    async fn reste_rendu_malgre_les_silences() {
        let debut = Instant::now();
        let (lignes, echecs) = lignes("muet.exemple.test.").await;
        assert_eq!(lignes, [r#"TXT   "reste""#]);
        assert_eq!(echecs.len(), 9);
        assert!(debut.elapsed().as_secs() < 15);
    }

    /// À 1,1 s par réponse, les questions posées une par une aux deux serveurs prendraient 22 s.
    #[tokio::test]
    async fn serveur_lent() {
        let debut = Instant::now();
        let lent = lignes("lent.exemple.test.").await;
        assert_eq!(lent, (vec![r#"TXT   "tard""#.into()], vec![]));
        assert!(debut.elapsed().as_secs() < 10);
    }

    #[tokio::test]
    async fn debit_limite_par_le_serveur() {
        let debit = lignes("debit.exemple.test.").await;
        assert_eq!(debit, (vec![r#"TXT   "complet""#.into()], vec![]));
    }

    #[tokio::test]
    async fn aucun_serveur_utilisable() {
        let nom = "exemple.test.".parse().unwrap();
        assert!(interroger(&[faux_serveur(Vec::new())], &nom).await.is_err());
    }
}
