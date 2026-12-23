use hickory_resolver::config::{NameServerConfig, ResolveHosts, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::net::NetError;
use hickory_resolver::proto::rr::{Name, RData, Record, RecordType};
use hickory_resolver::system_conf::read_system_conf;
use hickory_resolver::TokioResolver;
use std::env;
use std::error::Error;

/// CNAME vient en premier : un alias n'a aucun autre enregistrement (RFC 1034, 3.6.2).
const TYPES: [RecordType; 8] = [
    RecordType::CNAME,
    RecordType::SOA,
    RecordType::NS,
    RecordType::A,
    RecordType::AAAA,
    RecordType::MX,
    RecordType::PTR,
    RecordType::TXT,
];

/// Rend un résolveur limité à ce serveur, s'il accepte de répondre au sujet de `nom`.
async fn essayer(serveur: &NameServerConfig, nom: &Name) -> Result<TokioResolver, NetError> {
    let config = ResolverConfig::from_name_servers(vec![serveur.clone()]);
    let mut constructeur =
        TokioResolver::builder_with_config(config, TokioRuntimeProvider::default());
    let options = constructeur.options_mut();
    // /etc/hosts n'est pas le DNS.
    options.use_hosts_file = ResolveHosts::Never;
    // Un serveur muet est abandonné après 5 s au lieu de 15.
    options.attempts = 0;
    let resolveur = constructeur.build()?;
    // Deux essais : un bon serveur échoue sur A quand l'alias mène à un domaine mort.
    let essais = tokio::join!(
        resolveur.lookup(nom.clone(), RecordType::A),
        resolveur.lookup(nom.clone(), RecordType::CNAME),
    );
    match essais {
        (Err(a), Err(cname)) if !a.is_no_records_found() && !cname.is_no_records_found() => Err(a),
        _ => Ok(resolveur),
    }
}

/// Premier serveur utilisable, dans l'ordre de la liste.
/// Avec la liste entière, hickory en interrogerait deux à la fois et s'arrêterait au premier refus.
async fn choisir(serveurs: &[NameServerConfig], nom: &Name) -> Option<TokioResolver> {
    for serveur in serveurs {
        match essayer(serveur, nom).await {
            Ok(resolveur) => return Some(resolveur),
            Err(e) => eprintln!("Serveur {} écarté: {e}", serveur.ip),
        }
    }
    None
}

/// Demande chaque type à part, car beaucoup de serveurs refusent ANY (RFC 8482).
/// Rend les enregistrements trouvés et les types restés sans réponse.
async fn releve(resolveur: &TokioResolver, nom: &Name) -> (Vec<Record>, Vec<String>) {
    let mut trouves = Vec::new();
    let mut echecs = Vec::new();
    for genre in TYPES {
        match resolveur.lookup(nom.clone(), genre).await {
            Ok(reponse) => trouves.extend_from_slice(reponse.answers()),
            Err(e) if e.is_no_records_found() => {}
            Err(e) => echecs.push(format!("{genre}: {e}")),
        }
        if genre == RecordType::CNAME && !trouves.is_empty() {
            break;
        }
    }
    (trouves, echecs)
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
    let mut nom: Name = host.parse()?;
    // Nom complet : sinon le domaine de recherche de resolv.conf serait essayé aussi.
    nom.set_fqdn(true);

    let resolveur = choisir(serveurs, &nom)
        .await
        .ok_or("aucun serveur DNS utilisable")?;
    let (trouves, echecs) = releve(&resolveur, &nom).await;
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

    /// Questions qui mettent les faux serveurs en panne.
    const PANNES: [(&str, RecordType); 2] = [
        ("panne.exemple.test.", RecordType::CNAME),
        ("perdu.exemple.test.", RecordType::A),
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
            }
            // Un alias est rendu quel que soit le type demandé.
            let types = [genre, RecordType::CNAME];
            let connus = zone.iter().filter(|r| r.name == *question.name());
            reponse.add_answers(connus.filter(|r| types.contains(&r.record_type())).cloned());
            reponse.add_query(question);
            prise.send_to(&reponse.to_vec().unwrap(), client).unwrap();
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
            Record::from_rdata("exemple.test.".parse().unwrap(), 60, RData::TXT(txt)),
            enregistrement("www.exemple.test.", RecordType::CNAME, "exemple.test."),
            enregistrement("panne.exemple.test.", RecordType::A, "192.0.2.12"),
            enregistrement("perdu.exemple.test.", RecordType::CNAME, "mort.test."),
            enregistrement("10.2.0.192.in-addr.arpa.", RecordType::PTR, "exemple.test."),
        ]
    }

    /// Relevé de `nom` avec deux serveurs, dont le premier refuse tout.
    async fn lignes(nom: &str) -> (Vec<String>, Vec<String>) {
        let serveurs = [faux_serveur(Vec::new()), faux_serveur(zone())];
        let nom = nom.parse().unwrap();
        let resolveur = choisir(&serveurs, &nom).await.unwrap();
        let (trouves, echecs) = releve(&resolveur, &nom).await;
        (trouves.iter().map(ligne).collect(), echecs)
    }

    #[tokio::test]
    async fn tous_les_types_du_nom() {
        let (lignes, echecs) = lignes("exemple.test.").await;
        assert_eq!(
            lignes,
            [
                "SOA   ns1.exemple.test. admin.exemple.test. 7 3600 600 86400 60",
                "NS    ns1.exemple.test.",
                "A     192.0.2.10",
                "AAAA  2001:db8::10",
                "MX    10 mail.exemple.test.",
                r#"TXT   "l'\xe9t\xe9" "suite""#,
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
        assert!(echecs.len() == 1 && echecs[0].starts_with("CNAME: "));
        let serveurs = [faux_serveur(zone())];
        assert!(chercher("panne.exemple.test", &serveurs).await.is_err());
        assert!(chercher("exemple.test", &serveurs).await.is_ok());
    }

    #[tokio::test]
    async fn aucun_serveur_utilisable() {
        let nom = "exemple.test.".parse().unwrap();
        assert!(choisir(&[faux_serveur(Vec::new())], &nom).await.is_none());
    }
}
