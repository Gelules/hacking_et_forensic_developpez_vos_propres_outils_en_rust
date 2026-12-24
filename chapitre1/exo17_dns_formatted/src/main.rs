use exo16_dns_authoritative::{demander, donnee, interroger, serveurs_de_noms, TYPES};
use hickory_resolver::proto::rr::RecordType::{self, A, CNAME};
use hickory_resolver::proto::rr::{Name, RData, Record};
use hickory_resolver::proto::ProtoError;
use hickory_resolver::system_conf::read_system_conf;
use hickory_resolver::TokioResolver;
use std::collections::VecDeque;
use std::env;
use std::error::Error;
use std::io::{self, Write};
use std::net::IpAddr;

fn ligne(numero: usize, enregistrement: &Record) -> String {
    let libelle = match &enregistrement.data {
        RData::A(_) | RData::AAAA(_) => "adresse IP:",
        RData::PTR(_) => "nom d'hôte:",
        RData::CNAME(_) => "Alias pour:",
        RData::NS(_) => "Serveur de noms:",
        RData::MX(_) => "Serveur Mail:",
        RData::SOA(_) => "Autorité de départ:",
        _ => "Data:",
    };
    let donnee = match &enregistrement.data {
        RData::MX(mx) => format!("{}, priorité {}", mx.exchange, mx.preference),
        RData::SOA(soa) => format!(
            "\n{}\n{}\nserial {}\nrefresh {} s\nretry {} s\nexpire {} s\nminimum {} s",
            soa.mname, soa.rname, soa.serial, soa.refresh, soa.retry, soa.expire, soa.minimum
        )
        .replace('\n', "\n      "),
        _ => donnee(enregistrement),
    };
    let genre = enregistrement.record_type().to_string();
    format!("{numero:<2} {genre:<5} {libelle:<12} {donnee}")
}

/// Nom à chercher ensuite, et les types à demander pour lui.
fn suite(enregistrement: &Record) -> Option<(Name, &'static [RecordType])> {
    let (nom, types): (_, &[RecordType]) = match &enregistrement.data {
        // Avec A seul, hickory poursuivrait un alias auprès de ce serveur, qui refuse les autres zones.
        RData::NS(nom) => (&nom.0, &[CNAME, A]),
        RData::MX(mx) => (&mx.exchange, &[CNAME, A]),
        RData::CNAME(nom) => (&nom.0, &TYPES),
        RData::PTR(nom) => (&nom.0, &TYPES),
        _ => return None,
    };
    // « MX 0 . » annonce un domaine sans messagerie (RFC 7505).
    (!nom.is_root()).then(|| (nom.clone(), types))
}

/// Affiche un bloc pour `nom`, puis un pour chaque serveur, alias ou machine rencontré.
/// Rend faux si `nom` est introuvable ou si une question est restée sans réponse.
async fn explorer(
    resolveur: &TokioResolver,
    nom: Name,
    port: u16,
    sortie: &mut impl Write,
) -> io::Result<bool> {
    let mut complet = true;
    let mut vus = Vec::new();
    let mut file = VecDeque::from([(nom, &TYPES[..])]);
    while let Some((nom, types)) = file.pop_front() {
        if vus.contains(&nom) {
            continue;
        }
        let portee = match types {
            [_, genre] => format!("type {genre}"),
            _ => "tous les types".into(),
        };
        writeln!(sortie, "{}", "-".repeat(77))?;
        writeln!(sortie, "Résultats pour {nom} ({portee})\n")?;

        let (machines, mut echecs) = serveurs_de_noms(resolveur, &nom).await;
        if machines.is_empty() {
            echecs.push("aucun serveur de noms".into());
        }
        let (trouves, mut manques) = demander(resolveur, &machines, &nom, types, port).await;
        // Un échec en route ne compte pas si des enregistrements sont trouvés.
        if !trouves.is_empty() {
            echecs.clear();
            // Une machine dont l'adresse est trouvée n'est pas un alias : l'échec de CNAME ne cache rien.
            if types == [CNAME, A] {
                manques.clear();
            }
        }
        echecs.extend(manques);
        for (i, enregistrement) in trouves.iter().enumerate() {
            writeln!(sortie, "{}", ligne(i + 1, enregistrement))?;
            file.extend(suite(enregistrement));
        }
        for echec in &echecs {
            writeln!(sortie, "erreur: {echec}")?;
        }
        if trouves.is_empty() && echecs.is_empty() {
            writeln!(sortie, "pas trouvé")?;
        }
        // Le nom demandé doit exister ; un serveur sans adresse n'est qu'un constat.
        complet &= echecs.is_empty() && !(trouves.is_empty() && vus.is_empty());
        vus.push(nom);
    }
    Ok(complet)
}

/// Nom complet à chercher ; pour une adresse, son nom inverse.
fn nom_dns(texte: &str) -> Result<Name, ProtoError> {
    let mut nom = match texte.parse::<IpAddr>() {
        Ok(ip) => Name::from(ip),
        Err(_) => texte.parse()?,
    };
    // Les noms reçus sont complets : sans cela, les serveurs de `nom` lui-même seraient ignorés.
    nom.set_fqdn(true);
    Ok(nom)
}

async fn chercher(host: &str) -> Result<bool, Box<dyn Error>> {
    let nom = nom_dns(host)?;
    let (config, _) = read_system_conf()?;
    let (resolveur, ..) = interroger(config.name_servers(), &nom, &[CNAME, A]).await?;
    Ok(explorer(&resolveur, nom, 53, &mut io::stdout()).await?)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let host = env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    match chercher(&host).await {
        Ok(true) => return,
        Ok(false) => eprintln!("Erreur DNS: nom introuvable ou résultat incomplet"),
        Err(e) => eprintln!("Erreur DNS: {e}"),
    }
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use exo16_dns_authoritative::serveur;
    use hickory_resolver::proto::op::{Message, OpCode, ResponseCode};
    use std::net::{Ipv4Addr, UdpSocket};
    use std::thread;

    /// Lance un faux serveur DNS sur 127.0.0.1, qui répond d'après `zone`, et rend son port.
    /// Il échoue sur les questions de `pannes` ; sans zone il refuse tout.
    fn faux_serveur(
        zone: &[(&str, RecordType, &str)],
        pannes: &'static [(&str, RecordType)],
    ) -> u16 {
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
            } else if pannes.contains(&(nom.as_str(), genre)) {
                reponse.metadata.response_code = ResponseCode::ServFail;
            }
            // Un alias est rendu quel que soit le type demandé.
            let types = [genre, RecordType::CNAME];
            let connus = zone.iter().filter(|r| r.name == *question.name());
            reponse.add_answers(connus.filter(|r| types.contains(&r.record_type())).cloned());
            reponse.add_query(question);
            prise.send_to(&reponse.to_vec().unwrap(), client).unwrap();
        });
        port
    }

    /// Cherche `nom` sur une machine qui a deux serveurs : le premier refuse tout,
    /// l'autre ne connaît que le serveur de noms de arpa, test et exemple.test.
    async fn exploration(nom: &str) -> (bool, String) {
        let habituel = faux_serveur(
            &[
                ("arpa.", RecordType::NS, "ns1.exemple.test."),
                ("test.", RecordType::NS, "ns1.exemple.test."),
                ("exemple.test.", RecordType::NS, "ns1.exemple.test."),
                ("ns1.exemple.test.", RecordType::A, "127.0.0.1"),
            ],
            &[
                ("panne.exemple.test.", RecordType::NS),
                ("perdu.exemple.test.", RecordType::A),
                ("mort.test.", RecordType::NS),
            ],
        );
        let serveurs = [faux_serveur(&[], &[]), habituel]
            .map(|port| serveur(Ipv4Addr::LOCALHOST.into(), port));
        let soa = "ns1.exemple.test. admin.exemple.test. 7 3600 600 86400 60";
        let autorite = faux_serveur(
            &[
                ("www.exemple.test.", RecordType::CNAME, "exemple.test."),
                ("exemple.test.", RecordType::SOA, soa),
                ("exemple.test.", RecordType::NS, "ns1.exemple.test."),
                ("exemple.test.", RecordType::A, "192.0.2.10"),
                ("exemple.test.", RecordType::AAAA, "2001:db8::10"),
                ("exemple.test.", RecordType::MX, "10 mail.exemple.test."),
                ("exemple.test.", RecordType::MX, "20 ns1.exemple.test."),
                ("exemple.test.", RecordType::SRV, "0 100 389 dc.test."),
                ("exemple.test.", RecordType::TXT, "l'essai"),
                ("ns1.exemple.test.", RecordType::A, "127.0.0.1"),
                ("muette.exemple.test.", RecordType::MX, "0 ."),
                ("panne.exemple.test.", RecordType::A, "192.0.2.12"),
                ("perdu.exemple.test.", RecordType::CNAME, "mort.test."),
                ("alias.exemple.test.", RecordType::MX, "5 mx.exemple.test."),
                ("mx.exemple.test.", RecordType::CNAME, "mx.hors.test."),
                ("10.2.0.192.in-addr.arpa.", RecordType::PTR, "exemple.test."),
            ],
            &[
                ("panne.exemple.test.", RecordType::CNAME),
                ("ns1.exemple.test.", RecordType::CNAME),
                ("mx.hors.test.", RecordType::A),
            ],
        );

        let mut sortie = Vec::new();
        let nom = nom_dns(nom).unwrap();
        let (resolveur, ..) = interroger(&serveurs, &nom, &[CNAME, A]).await.unwrap();
        let complet = explorer(&resolveur, nom, autorite, &mut sortie).await;
        (complet.unwrap(), String::from_utf8(sortie).unwrap())
    }

    #[tokio::test]
    async fn blocs_numerotes_et_cibles_suivies() {
        let (complet, texte) = exploration("www.exemple.test").await;
        let attendu = r#"
Résultats pour www.exemple.test. (tous les types)

1  CNAME Alias pour:  exemple.test.

Résultats pour exemple.test. (tous les types)

1  A     adresse IP:  192.0.2.10
2  AAAA  adresse IP:  2001:db8::10
3  SOA   Autorité de départ:
      ns1.exemple.test.
      admin.exemple.test.
      serial 7
      refresh 3600 s
      retry 600 s
      expire 86400 s
      minimum 60 s
4  NS    Serveur de noms: ns1.exemple.test.
5  MX    Serveur Mail: mail.exemple.test., priorité 10
6  MX    Serveur Mail: ns1.exemple.test., priorité 20
7  SRV   Data:        0 100 389 dc.test.
8  TXT   Data:        "l'essai"

Résultats pour ns1.exemple.test. (type A)

1  A     adresse IP:  127.0.0.1

Résultats pour mail.exemple.test. (type A)

pas trouvé
"#;
        let texte = texte.replace(&"-".repeat(77), "").replace(": \n", ":\n");
        assert_eq!(texte, attendu);
        assert!(complet);
    }

    #[tokio::test]
    async fn bilan_de_la_recherche() {
        let (complet, texte) = exploration("absent.exemple.test").await;
        assert!(!complet && texte.ends_with("\n\npas trouvé\n"), "{texte}");

        let (complet, texte) = exploration("panne.exemple.test").await;
        let partiel = "\n\n1  A     adresse IP:  192.0.2.12\nerreur: CNAME: ";
        assert!(!complet && texte.contains(partiel), "{texte}");

        let (complet, texte) = exploration("perdu.exemple.test").await;
        let alias = "\n\n1  CNAME Alias pour:  mort.test.\n---";
        assert!(!complet && texte.contains(alias), "{texte}");
        assert!(texte.contains("\n\nerreur: NS de mort.test.: "), "{texte}");

        // Le serveur de messagerie est un alias vers un domaine que ce serveur ne sert pas.
        let (_, texte) = exploration("alias.exemple.test").await;
        let alias = "mx.exemple.test. (type A)\n\n1  CNAME Alias pour:  mx.hors.test.\n---";
        assert!(texte.contains(alias), "{texte}");

        let (complet, texte) = exploration("muette.exemple.test").await;
        assert!(complet && texte.ends_with(" ., priorité 0\n"), "{texte}");
    }

    #[tokio::test]
    async fn adresse_suivie_jusqu_a_sa_machine() {
        let (complet, texte) = exploration("192.0.2.10").await;
        for bloc in [
            "10.2.0.192.in-addr.arpa. (tous les types)\n\n1  PTR   nom d'hôte:  exemple.test.\n---",
            "Résultats pour exemple.test. (tous les types)\n\n1  A",
        ] {
            assert!(complet && texte.contains(bloc), "{texte}");
        }
    }
}
