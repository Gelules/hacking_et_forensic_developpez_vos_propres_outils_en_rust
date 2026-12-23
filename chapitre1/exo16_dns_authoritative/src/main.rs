use hickory_resolver::config::{LookupIpStrategy, NameServerConfig, ResolveHosts, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::net::NetError;
use hickory_resolver::proto::rr::{Name, RData, Record, RecordType};
use hickory_resolver::system_conf::read_system_conf;
use hickory_resolver::TokioResolver;
use std::env;
use std::error::Error;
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
async fn serveurs_de_noms(resolveur: &TokioResolver, nom: &Name) -> Vec<Name> {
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
                    return machines;
                }
            }
            Err(e) if e.is_no_records_found() => {}
            // Comme dans le livre, un échec n'empêche pas d'essayer le domaine parent.
            Err(e) => eprintln!("Serveurs de noms de {domaine} inconnus: {e}"),
        }
        domaine = domaine.base_name();
    }
    Vec::new()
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

fn serveur(ip: IpAddr, port: u16) -> NameServerConfig {
    let mut serveur = NameServerConfig::udp_and_tcp(ip);
    for connexion in &mut serveur.connections {
        connexion.port = port;
    }
    serveur
}

/// Interroge les serveurs de noms l'un après l'autre, jusqu'à celui qui a des enregistrements.
async fn demander(
    resolveur: &TokioResolver,
    machines: &[Name],
    nom: &Name,
    port: u16,
) -> (Vec<Record>, Vec<String>) {
    let mut echecs = Vec::new();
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
        let (trouves, manques) = releve(&direct, nom).await;
        if !trouves.is_empty() {
            return (trouves, manques);
        }
        echecs.extend(manques);
    }
    (Vec::new(), echecs)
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

async fn chercher(
    host: &str,
    serveurs: &[NameServerConfig],
    port: u16,
) -> Result<(), Box<dyn Error>> {
    let mut nom: Name = host.parse()?;
    // Nom complet : sinon le domaine de recherche de resolv.conf serait essayé aussi.
    nom.set_fqdn(true);

    let resolveur = choisir(serveurs, &nom)
        .await
        .ok_or("aucun serveur DNS utilisable")?;
    let machines = serveurs_de_noms(&resolveur, &nom).await;
    if machines.is_empty() {
        return Err(format!("impossible de trouver un serveur de noms pour {nom}").into());
    }
    let liste: Vec<_> = machines.iter().map(Name::to_string).collect();
    println!("Utilisation du serveur de noms: {}", liste.join(", "));

    let (trouves, echecs) = demander(&resolveur, &machines, &nom, port).await;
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
    use hickory_resolver::proto::op::{Message, OpCode, ResponseCode};
    use std::net::{Ipv4Addr, UdpSocket};
    use std::thread;

    /// Questions qui mettent les faux serveurs en panne.
    const PANNES: [(&str, RecordType); 2] = [
        ("panne.exemple.test.", RecordType::NS),
        ("perdu.exemple.test.", RecordType::A),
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
        ]);

        // Nom, enregistrement attendu, nombre de types en échec.
        let attendus = [
            ("exemple.test.", "TXT   \"original\"", 0),
            ("a.b.exemple.test.", "A     192.0.2.77", 0),
            ("www.exemple.test.", "CNAME autre.test.", 0),
            ("panne.exemple.test.", "A     192.0.2.78", 1),
            ("perdu.exemple.test.", "CNAME mort.test.", 0),
        ];
        for (nom, attendu, pannes) in attendus {
            let resultat = chercher(nom, &serveurs, autorite).await;
            assert_eq!(resultat.is_ok(), pannes == 0, "{nom}");
            let nom = nom.parse().unwrap();
            let resolveur = choisir(&serveurs, &nom).await.unwrap();
            let machines = serveurs_de_noms(&resolveur, &nom).await;
            let liste: Vec<_> = machines.iter().map(Name::to_string).collect();
            assert_eq!(liste, ["ns1.exemple.test.", "ns2.exemple.test."]);

            let (trouves, echecs) = demander(&resolveur, &machines, &nom, autorite).await;
            assert_eq!(trouves.iter().map(ligne).collect::<Vec<_>>(), [attendu]);
            assert_eq!(echecs.len(), pannes);
        }
    }
}
