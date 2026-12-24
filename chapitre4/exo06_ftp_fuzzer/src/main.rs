// Fuzzing FTP par blocs (p. 201-203) : USER, puis PASS, puis STOR ou d'autres commandes, session ouverte.

use exo05_http_fuzzer::Primitive::{self, *};
use exo05_http_fuzzer::{adresse, connecter, fuzzer, lire, premier_cas, Requete};
use std::io::{self, BufReader, ErrorKind, Write};
use std::net::TcpStream;
use std::time::Duration;
use std::{env, process};

/// Vrai si ces lignes font une réponse entière : « 220-… » se termine par « 220 … » (RFC 959, 4.2).
fn complete(reponse: &[u8]) -> bool {
    let ligne = reponse.split_inclusive(|c| *c == b'\n').next_back().unwrap_or_default();
    // Dans une réponse « 220-… », « 220 … » est la dernière ligne, pas « 2200 fichiers »
    let fin = |c: &u8| c.is_ascii_whitespace() || ligne.len() == reponse.len() && *c != b'-';
    ligne.get(..3) == reponse.get(..3) && ligne.get(3).is_none_or(fin)
}

/// Lit la bannière, puis envoie ces requêtes valides. Le serveur doit tout accepter.
fn ouvrir(adresse: &str, requetes: &[&Requete]) -> io::Result<BufReader<TcpStream>> {
    let mut flux = connecter(adresse)?;
    let mut requetes = requetes.iter();
    let mut ouverte = false;
    loop {
        let reponse = lire(&mut flux, complete)?;
        // Si USER suffit à ouvrir la session (230), un serveur peut répondre 503 à PASS.
        if !matches!(reponse[0], b'2' | b'3') && !(ouverte && reponse.starts_with(b"503")) {
            let reponse = reponse.trim_ascii_end().escape_ascii();
            return Err(io::Error::new(ErrorKind::PermissionDenied, format!("session refusée, « {reponse} »")));
        }
        // Sa suite passerait pour la réponse à la commande suivante.
        if reponse.get(3) == Some(&b'-') && !complete(&reponse) {
            return Err(io::Error::new(ErrorKind::TimedOut, "réponse incomplète"));
        }
        ouverte = reponse.starts_with(b"230");
        let Some(requete) = requetes.next() else { return Ok(flux) };
        flux.get_mut().write_all(&requete.valide())?;
    }
}

fn requete<'a>(commande: &'a str, argument: Primitive<'a>) -> Requete<'a> {
    let corps = vec![Statique(commande.as_bytes()), Delimiteur(b" "), argument, Statique(b"\r\n")];
    Requete { nom: commande, verbes: &[], corps }
}

fn main() {
    let args: Vec<String> = env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let Some(hote) = args.first() else {
        eprintln!("Usage: exo06_ftp_fuzzer <hôte[:port]> [user] [pass] [premier_cas] [commande]...");
        eprintln!("Par défaut : port 21, ftp, ftp, 1 et STOR");
        process::exit(1);
    };
    let adresse = adresse(hote, 21);
    let compte = |rang| Statique(args.get(rang).map_or("ftp", String::as_str).as_bytes());
    let (user, pass) = (requete("USER", compte(1)), requete("PASS", compte(2)));
    let stor = ["STOR".to_string()];
    let commandes = args.get(4..).filter(|c| !c.is_empty()).unwrap_or(&stor);
    let commandes: Vec<_> = commandes.iter().map(|c| requete(c, Chaine(b"AAAA"))).collect();
    let mut chemins = vec![vec![&user], vec![&user, &pass]];
    chemins.extend(commandes.iter().map(|commande| vec![&user, &pass, commande]));

    let pause = Duration::from_millis(250);
    let resultat = premier_cas(args.get(3))
        .and_then(|premier| fuzzer(&chemins, premier, pause, |avant| ouvrir(&adresse, avant), complete));
    if let Err(e) = resultat {
        eprintln!("Erreur: {e}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread;

    /// Ouvre une session sur un serveur qui envoie cette bannière, puis plus rien.
    fn session(banniere: &'static [u8]) -> Result<(), String> {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = ecoute.local_addr().unwrap().to_string();
        thread::spawn(move || {
            let (mut flux, _) = ecoute.accept().unwrap();
            flux.write_all(banniere).unwrap();
            let _ = flux.read(&mut [0]);
        });
        ouvrir(&adresse, &[]).map(drop).map_err(|e| e.to_string())
    }

    #[test]
    fn banniere_sans_fin_de_ligne_acceptee() {
        assert_eq!(session(b"220 pret"), Ok(()));
    }

    #[test]
    fn banniere_coupee_entre_deux_lignes_refusee() {
        // « les » n'est pas le code 220 : la bannière continue.
        assert_eq!(session(b"220-un\r\nles deux\r\n"), Err("réponse incomplète".into()));
    }
}
