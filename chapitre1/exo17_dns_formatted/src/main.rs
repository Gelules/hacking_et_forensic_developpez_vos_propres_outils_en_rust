use hickory_resolver::config::{LookupIpStrategy, NameServerConfig, ResolveHosts, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::net::NetError;
use hickory_resolver::proto::rr::{Name, RData, Record, RecordType};
use hickory_resolver::proto::ProtoError;
use hickory_resolver::system_conf::read_system_conf;
use hickory_resolver::TokioResolver;
use std::collections::VecDeque;
use std::env;
use std::error::Error;
use std::io::{self, Write};
use std::net::IpAddr;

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
    // IPv4 d'abord : bien des machines n'ont pas d'IPv6 qui fonctionne.
    options.ip_strategy = LookupIpStrategy::Ipv4AndIpv6;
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

/// Remonte de domaine en domaine jusqu'à celui qui a ses propres serveurs de noms.
/// Rend ces serveurs et les échecs rencontrés en route.
async fn serveurs_de_noms(resolveur: &TokioResolver, nom: &Name) -> (Vec<Name>, Vec<String>) {
    let mut echecs = Vec::new();
    let mut domaine = nom.clone();
    while !domaine.is_root() {
        match resolveur.lookup(domaine.clone(), RecordType::NS).await {
            Ok(reponse) => {
                let machines: Vec<_> = reponse
                    .answers()
                    .iter()
                    // La réponse pour un alias peut contenir les serveurs de sa cible.
                    .filter(|r| r.name == domaine)
                    .filter_map(|r| match &r.data {
                        RData::NS(ns) => Some(ns.0.clone()),
                        _ => None,
                    })
                    .collect();
                if !machines.is_empty() {
                    return (machines, echecs);
                }
            }
            Err(e) if e.is_no_records_found() => {}
            // Comme dans le livre, un échec n'empêche pas d'essayer le domaine parent.
            Err(e) => echecs.push(format!("NS de {domaine}: {e}")),
        }
        domaine = domaine.base_name();
    }
    (Vec::new(), echecs)
}

/// Demande chaque type à part, car beaucoup de serveurs refusent ANY (RFC 8482).
/// Rend les enregistrements trouvés et les types restés sans réponse.
async fn releve(
    resolveur: &TokioResolver,
    nom: &Name,
    types: &[RecordType],
) -> (Vec<Record>, Vec<String>) {
    let mut trouves = Vec::new();
    let mut echecs = Vec::new();
    for &genre in types {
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

fn serveur(ip: IpAddr, port: u16) -> NameServerConfig {
    let mut serveur = NameServerConfig::udp_and_tcp(ip);
    for connexion in &mut serveur.connections {
        connexion.port = port;
    }
    serveur
}

/// Interroge les serveurs de noms l'un après l'autre, jusqu'à celui qui a des enregistrements.
/// Rend aussi les échecs qui ont pu cacher des enregistrements.
async fn demander(
    resolveur: &TokioResolver,
    nom: &Name,
    types: &[RecordType],
    port: u16,
) -> (Vec<Record>, Vec<String>) {
    let (machines, mut echecs) = serveurs_de_noms(resolveur, nom).await;
    if machines.is_empty() {
        echecs.push("aucun serveur de noms".into());
    }
    for machine in machines {
        let adresses: Vec<_> = match resolveur.lookup_ip(machine.clone()).await {
            Ok(adresses) => adresses.iter().map(|ip| serveur(ip, port)).collect(),
            Err(e) => {
                eprintln!("Adresse de {machine} introuvable: {e}");
                Vec::new()
            }
        };
        let Some(direct) = choisir(&adresses, nom).await else {
            echecs.push(format!("{machine} injoignable"));
            continue;
        };
        let (trouves, manques) = releve(&direct, nom, types).await;
        if !trouves.is_empty() {
            return (trouves, manques);
        }
        echecs.extend(manques);
    }
    (Vec::new(), echecs)
}

fn ligne(numero: usize, enregistrement: &Record) -> String {
    let (libelle, donnee) = match &enregistrement.data {
        RData::A(ip) => ("adresse IP:", ip.to_string()),
        RData::AAAA(ip) => ("adresse IP:", ip.to_string()),
        RData::PTR(nom) => ("nom d'hôte:", nom.to_string()),
        RData::CNAME(nom) => ("Alias pour:", nom.to_string()),
        RData::NS(nom) => ("Serveur de noms:", nom.to_string()),
        RData::MX(mx) => (
            "Serveur Mail:",
            format!("{}, priorité {}", mx.exchange, mx.preference),
        ),
        RData::SOA(soa) => (
            "Autorité de départ:",
            [
                String::new(),
                soa.mname.to_string(),
                soa.rname.to_string(),
                format!("serial {}", soa.serial),
                format!("refresh {} s", soa.refresh),
                format!("retry {} s", soa.retry),
                format!("expire {} s", soa.expire),
                format!("minimum {} s", soa.minimum),
            ]
            .join("\n      "),
        ),
        // Un TXT contient des octets quelconques : les échapper n'en perd aucun.
        RData::TXT(txt) => (
            "Data:",
            txt.txt_data
                .iter()
                .map(|chaine| format!("\"{}\"", chaine.escape_ascii()))
                .collect::<Vec<_>>()
                .join(" ")
                .replace("\\'", "'"),
        ),
        autre => ("Data:", autre.to_string()),
    };
    let genre = enregistrement.record_type().to_string();
    format!("{numero:<2} {genre:<5} {libelle:<12} {donnee}")
}

/// Nom à chercher ensuite, et les types à demander pour lui.
fn suite(enregistrement: &Record) -> Option<(Name, &'static [RecordType])> {
    let (nom, types): (_, &[RecordType]) = match &enregistrement.data {
        // Avec A seul, hickory poursuivrait un alias auprès de ce serveur, qui refuse les autres zones.
        RData::NS(nom) => (&nom.0, &[RecordType::CNAME, RecordType::A]),
        RData::MX(mx) => (&mx.exchange, &[RecordType::CNAME, RecordType::A]),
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

        let (trouves, echecs) = demander(resolveur, &nom, types, port).await;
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
    // Sinon le domaine de recherche de resolv.conf serait essayé aussi.
    nom.set_fqdn(true);
    Ok(nom)
}

async fn chercher(host: &str) -> Result<bool, Box<dyn Error>> {
    let nom = nom_dns(host)?;
    let (config, _) = read_system_conf()?;
    let resolveur = choisir(config.name_servers(), &nom)
        .await
        .ok_or("aucun serveur DNS utilisable")?;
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
    /// l'autre ne connaît que le serveur de noms de test et de exemple.test.
    async fn exploration(nom: &str) -> (bool, String) {
        let habituel = faux_serveur(
            &[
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
                ("exemple.test.", RecordType::TXT, "l'essai"),
                ("ns1.exemple.test.", RecordType::A, "127.0.0.1"),
                ("muette.exemple.test.", RecordType::MX, "0 ."),
                ("panne.exemple.test.", RecordType::A, "192.0.2.12"),
                ("perdu.exemple.test.", RecordType::CNAME, "mort.test."),
                ("alias.exemple.test.", RecordType::MX, "5 mx.exemple.test."),
                ("mx.exemple.test.", RecordType::CNAME, "mx.hors.test."),
            ],
            &[
                ("panne.exemple.test.", RecordType::CNAME),
                ("mx.hors.test.", RecordType::A),
            ],
        );

        let mut sortie = Vec::new();
        let nom = nom_dns(nom).unwrap();
        let resolveur = choisir(&serveurs, &nom).await.unwrap();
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

1  SOA   Autorité de départ:
      ns1.exemple.test.
      admin.exemple.test.
      serial 7
      refresh 3600 s
      retry 600 s
      expire 86400 s
      minimum 60 s
2  NS    Serveur de noms: ns1.exemple.test.
3  A     adresse IP:  192.0.2.10
4  AAAA  adresse IP:  2001:db8::10
5  MX    Serveur Mail: mail.exemple.test., priorité 10
6  MX    Serveur Mail: ns1.exemple.test., priorité 20
7  TXT   Data:        "l'essai"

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

    #[test]
    fn adresse_convertie_en_nom_inverse() {
        let inverse = nom_dns("192.0.2.10").unwrap();
        assert_eq!(inverse.to_string(), "10.2.0.192.in-addr.arpa.");
    }
}
