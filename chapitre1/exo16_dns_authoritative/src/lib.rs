//! Recherche DNS auprès des serveurs faisant autorité, réutilisée par exo17 comme dans le livre.

use hickory_resolver::config::{LookupIpStrategy, NameServerConfig, ResolveHosts, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::net::NetError;
use hickory_resolver::proto::rr::RecordType::{
    self, A, AAAA, CAA, CNAME, MX, NS, PTR, SOA, SRV, TXT,
};
use hickory_resolver::proto::rr::{Name, RData, Record};
use hickory_resolver::TokioResolver;
use std::collections::VecDeque;
use std::error::Error;
use std::net::IpAddr;

/// CNAME vient en premier : un alias n'a aucun autre enregistrement (RFC 1034, 3.6.2).
/// A vient ensuite : le serveur qui échoue sur les deux et ne donne rien d'autre est écarté.
pub const TYPES: [RecordType; 10] = [CNAME, A, AAAA, SOA, NS, MX, PTR, SRV, TXT, CAA];

/// Interroge le premier serveur qui répond, dans l'ordre de la liste : confiée entière à
/// hickory, elle serait abandonnée au premier refus.
/// Demande chaque type à part, car beaucoup de serveurs refusent ANY (RFC 8482), et l'un après
/// l'autre : un serveur qui limite son débit perd une partie des questions posées ensemble.
/// Après un silence, qui dure 5 s, les questions restantes partent quand même ensemble.
/// Rend un résolveur limité à ce serveur, les enregistrements et les types restés sans réponse.
pub async fn interroger(
    serveurs: &[NameServerConfig],
    nom: &Name,
    types: &[RecordType],
) -> Result<(TokioResolver, Vec<Record>, Vec<String>), Box<dyn Error>> {
    for serveur in serveurs {
        let config = ResolverConfig::from_name_servers(vec![serveur.clone()]);
        let mut constructeur =
            TokioResolver::builder_with_config(config, TokioRuntimeProvider::default());
        let options = constructeur.options_mut();
        // /etc/hosts n'est pas le DNS.
        options.use_hosts_file = ResolveHosts::Never;
        // Une question sans réponse est abandonnée après 5 s au lieu de 15.
        options.attempts = 0;
        // IPv4 d'abord : bien des machines n'ont pas d'IPv6 qui fonctionne.
        options.ip_strategy = LookupIpStrategy::Ipv4AndIpv6;
        let resolveur = constructeur.build()?;
        let poser = |&genre: &RecordType| {
            let (resolveur, nom) = (resolveur.clone(), nom.clone());
            tokio::spawn(async move { resolveur.lookup(nom, genre).await })
        };

        let (mut trouves, mut echecs) = (Vec::new(), Vec::new());
        let mut posees = VecDeque::new();
        for (i, genre) in types.iter().enumerate() {
            let question = posees.pop_front().unwrap_or_else(|| poser(genre));
            match question.await? {
                Ok(reponse) => trouves.extend_from_slice(reponse.answers()),
                Err(e) if e.is_no_records_found() => {}
                Err(e) => {
                    echecs.push(format!("{genre}: {e}"));
                    if matches!(e, NetError::Timeout) && posees.is_empty() {
                        posees.extend(types[i + 1..].iter().map(poser));
                    }
                }
            }
            if *genre == CNAME && !trouves.is_empty() {
                break;
            }
        }
        if trouves.is_empty() && echecs.get(1).is_some_and(|echec| echec.starts_with("A: ")) {
            eprintln!("Serveur {} écarté: {}", serveur.ip, echecs[0]);
            continue;
        }
        return Ok((resolveur, trouves, echecs));
    }
    Err("aucun serveur DNS utilisable".into())
}

/// Remonte de domaine en domaine jusqu'à celui qui a ses propres serveurs de noms.
/// Rend ces serveurs et les échecs rencontrés en route.
pub async fn serveurs_de_noms(resolveur: &TokioResolver, nom: &Name) -> (Vec<Name>, Vec<String>) {
    let mut echecs = Vec::new();
    let mut domaine = nom.clone();
    while !domaine.is_root() {
        match resolveur.lookup(domaine.clone(), NS).await {
            Ok(reponse) => {
                let machines: Vec<_> = reponse
                    .answers()
                    .iter()
                    .filter_map(|r| match &r.data {
                        // La réponse pour un alias peut contenir les serveurs de sa cible.
                        RData::NS(ns) if r.name == domaine => Some(ns.0.clone()),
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

pub fn serveur(ip: IpAddr, port: u16) -> NameServerConfig {
    let mut serveur = NameServerConfig::udp_and_tcp(ip);
    for connexion in &mut serveur.connections {
        connexion.port = port;
    }
    serveur
}

/// Interroge les serveurs de noms l'un après l'autre, jusqu'à celui qui a des enregistrements.
/// Rend aussi les échecs qui ont pu cacher des enregistrements.
pub async fn demander(
    resolveur: &TokioResolver,
    machines: &[Name],
    nom: &Name,
    types: &[RecordType],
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
        match interroger(&adresses, nom, types).await {
            Ok((_, trouves, manques)) if !trouves.is_empty() => return (trouves, manques),
            Ok((_, _, manques)) => echecs.extend(manques),
            Err(_) => echecs.push(format!("{machine} injoignable")),
        }
    }
    (Vec::new(), echecs)
}

/// Donnée d'un enregistrement, en texte.
pub fn donnee(enregistrement: &Record) -> String {
    match &enregistrement.data {
        // Un TXT contient des octets quelconques : les échapper n'en perd aucun.
        RData::TXT(txt) => txt
            .txt_data
            .iter()
            .map(|chaine| format!("\"{}\"", chaine.escape_ascii()))
            .collect::<Vec<_>>()
            .join(" ")
            .replace("\\'", "'"),
        autre => autre.to_string(),
    }
}
