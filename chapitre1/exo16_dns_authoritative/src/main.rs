use exo16_dns_authoritative::{demander, donnee, interroger, serveurs_de_noms, TYPES};
use hickory_resolver::config::NameServerConfig;
use hickory_resolver::proto::rr::RecordType::{A, CNAME};
use hickory_resolver::proto::rr::{Name, Record};
use hickory_resolver::system_conf::read_system_conf;
use std::env;
use std::error::Error;

fn ligne(enregistrement: &Record) -> String {
    let genre = enregistrement.record_type().to_string();
    format!("{genre:<5} {}", donnee(enregistrement))
}

async fn chercher(
    host: &str,
    serveurs: &[NameServerConfig],
    port: u16,
) -> Result<(), Box<dyn Error>> {
    let mut nom: Name = host.parse()?;
    // Les noms reçus sont complets : sans cela, les serveurs de `nom` lui-même seraient ignorés.
    nom.set_fqdn(true);

    let (resolveur, ..) = interroger(serveurs, &nom, &[CNAME, A]).await?;
    let (machines, echecs) = serveurs_de_noms(&resolveur, &nom).await;
    for echec in echecs {
        eprintln!("{echec}");
    }
    if machines.is_empty() {
        return Err(format!("impossible de trouver un serveur de noms pour {nom}").into());
    }
    let liste: Vec<_> = machines.iter().map(Name::to_string).collect();
    println!("Utilisation du serveur de noms: {}", liste.join(", "));

    let (trouves, echecs) = demander(&resolveur, &machines, &nom, &TYPES, port).await;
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
        Ok((config, _)) => chercher(&host, config.name_servers(), 53).await,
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
    use exo16_dns_authoritative::serveur;
    use hickory_resolver::proto::op::{Message, OpCode, ResponseCode};
    use hickory_resolver::proto::rr::{RData, RecordType};
    use std::net::{Ipv4Addr, UdpSocket};
    use std::thread;
    use std::time::{Duration, Instant};

    /// Questions qui mettent les faux serveurs en panne.
    const PANNES: [(&str, RecordType); 4] = [
        ("panne.exemple.test.", RecordType::NS),
        ("perdu.exemple.test.", RecordType::A),
        ("refus.exemple.test.", RecordType::CNAME),
        ("refus.exemple.test.", RecordType::A),
    ];

    /// Lance un faux serveur DNS sur 127.0.0.1, qui répond d'après `zone`, et rend son port.
    /// Sans zone il refuse tout.
    fn faux_serveur(zone: &[(&str, RecordType, &str)]) -> u16 {
        let zone: Vec<_> = zone
            .iter()
            .map(|(nom, genre, donnee)| {
                let donnee = RData::try_from_str(*genre, donnee).unwrap();
                Record::from_rdata(nom.parse().unwrap(), 60, donnee)
            })
            .collect();
        let prise = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = prise.local_addr().unwrap().port();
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
        port
    }

    #[tokio::test]
    async fn interroge_le_serveur_faisant_autorite() {
        // ns1 n'a pas d'adresse : il faut passer à ns2.
        let habituel = faux_serveur(&[
            ("exemple.test.", RecordType::NS, "ns1.exemple.test."),
            ("exemple.test.", RecordType::NS, "ns2.exemple.test."),
            ("ns2.exemple.test.", RecordType::A, "127.0.0.1"),
            ("exemple.test.", RecordType::TXT, "copie"),
            ("www.exemple.test.", RecordType::CNAME, "autre.test."),
            ("autre.test.", RecordType::NS, "ns.autre.test."),
        ]);
        // Le premier serveur de la machine refuse tout : il faut passer au second.
        let serveurs =
            [faux_serveur(&[]), habituel].map(|port| serveur(Ipv4Addr::LOCALHOST.into(), port));
        let autorite = faux_serveur(&[
            ("exemple.test.", RecordType::TXT, "original"),
            ("a.b.exemple.test.", RecordType::A, "192.0.2.77"),
            ("www.exemple.test.", RecordType::CNAME, "autre.test."),
            ("panne.exemple.test.", RecordType::A, "192.0.2.78"),
            ("perdu.exemple.test.", RecordType::CNAME, "mort.test."),
            ("srv.exemple.test.", RecordType::SRV, "0 100 389 dc.test."),
            ("caa.exemple.test.", RecordType::CAA, r#"0 issue "ca.test""#),
            ("debit.exemple.test.", RecordType::TXT, "complet"),
        ]);

        // Nom, enregistrement attendu, nombre de types en échec.
        let attendus = [
            ("exemple.test.", "TXT   \"original\"", 0),
            ("a.b.exemple.test.", "A     192.0.2.77", 0),
            ("www.exemple.test.", "CNAME autre.test.", 0),
            ("panne.exemple.test.", "A     192.0.2.78", 1),
            ("perdu.exemple.test.", "CNAME mort.test.", 0),
            ("srv.exemple.test.", "SRV   0 100 389 dc.test.", 0),
            ("caa.exemple.test.", r#"CAA   0 issue "ca.test""#, 0),
            ("debit.exemple.test.", "TXT   \"complet\"", 0),
        ];
        for (nom, attendu, pannes) in attendus {
            let resultat = chercher(nom, &serveurs, autorite).await;
            assert_eq!(resultat.is_ok(), pannes == 0, "{nom}");
            let nom = nom.parse().unwrap();
            let (resolveur, ..) = interroger(&serveurs, &nom, &[CNAME, A]).await.unwrap();
            let (machines, _) = serveurs_de_noms(&resolveur, &nom).await;
            let liste: Vec<_> = machines.iter().map(Name::to_string).collect();
            assert_eq!(liste, ["ns1.exemple.test.", "ns2.exemple.test."]);

            let (trouves, echecs) = demander(&resolveur, &machines, &nom, &TYPES, autorite).await;
            assert_eq!(trouves.iter().map(ligne).collect::<Vec<_>>(), [attendu]);
            assert_eq!(echecs.len(), pannes);
        }
    }

    /// Le serveur échoue sur `pannes` types, mais donne le TXT de `nom`.
    async fn reste_rendu(nom: &str, pannes: usize) {
        let port = faux_serveur(&[(nom, RecordType::TXT, "reste")]);
        let serveurs = [serveur(Ipv4Addr::LOCALHOST.into(), port)];
        let nom = nom.parse().unwrap();
        let (_, trouves, echecs) = interroger(&serveurs, &nom, &TYPES).await.unwrap();
        let lignes: Vec<_> = trouves.iter().map(ligne).collect();
        assert_eq!(lignes, [r#"TXT   "reste""#]);
        assert_eq!(echecs.len(), pannes);
    }

    #[tokio::test]
    async fn reste_rendu_malgre_les_refus() {
        reste_rendu("refus.exemple.test.", 2).await;
    }

    #[tokio::test]
    #[ignore = "dure 10 s"]
    async fn reste_rendu_malgre_les_silences() {
        let debut = Instant::now();
        reste_rendu("muet.exemple.test.", 9).await;
        assert!(debut.elapsed().as_secs() < 15);
    }

    /// À 1,1 s par réponse, les dix questions posées une par une prendraient 11 s.
    #[tokio::test]
    async fn serveur_lent() {
        let debut = Instant::now();
        reste_rendu("lent.exemple.test.", 0).await;
        assert!(debut.elapsed().as_secs() < 5);
    }
}
