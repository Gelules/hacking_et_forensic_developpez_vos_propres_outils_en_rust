// Fuzzing FTP par blocs (p. 201-203) : USER, puis PASS, puis STOR ou d'autres commandes, session ouverte.

use exo05_http_fuzzer::Primitive::{self, *};
use exo05_http_fuzzer::{adresse, connecter, fuzzer, premier_cas, Requete};
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::net::TcpStream;
use std::time::Duration;
use std::{env, process};

/// Lit une réponse entière, en octets : « 220-… » se termine par « 220 … » (RFC 959, 4.2).
fn recv_reply(stream: &mut BufReader<TcpStream>) -> io::Result<Vec<u8>> {
    let mut reply = Vec::new();
    loop {
        let start = reply.len();
        stream.read_until(b'\n', &mut reply)?;
        let line = &reply[start..];
        if !line.ends_with(b"\n") {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        // Dans une réponse « 220-… », « 220 … » est la dernière ligne, pas « 2200 fichiers »
        let last = |c: &u8| c.is_ascii_whitespace() || start == 0 && *c != b'-';
        if line.get(..3) == reply.get(..3) && line.get(3).is_none_or(last) {
            return Ok(reply);
        }
    }
}

/// Lit la bannière, puis envoie ces requêtes valides. Le serveur doit tout accepter.
fn ouvrir(adresse: &str, requetes: &[&Requete]) -> io::Result<BufReader<TcpStream>> {
    let mut flux = connecter(adresse)?;
    let mut requetes = requetes.iter();
    let mut ouverte = false;
    loop {
        let reponse = recv_reply(&mut flux)?;
        // Si USER suffit à ouvrir la session (230), un serveur peut répondre 503 à PASS.
        if !matches!(reponse[0], b'2' | b'3') && !(ouverte && reponse.starts_with(b"503")) {
            let reponse = String::from_utf8_lossy(&reponse);
            return Err(io::Error::new(ErrorKind::PermissionDenied, format!("session refusée, {}", reponse.trim_end())));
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
        eprintln!("Usage: exo06_ftp_fuzzer <hôte[:port]> [utilisateur] [mot_de_passe] [premier_cas] [commande...]");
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
        .and_then(|premier| fuzzer(&chemins, premier, pause, |avant| ouvrir(&adresse, avant), recv_reply));
    if let Err(e) = resultat {
        eprintln!("Erreur: {e}");
        process::exit(1);
    }
}
