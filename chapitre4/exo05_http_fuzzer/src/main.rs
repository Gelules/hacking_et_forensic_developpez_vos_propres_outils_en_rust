// Fuzzing HTTP par blocs (p. 200-201) : verbes, POST, en-têtes et cookies des définitions Sulley du livre.

use exo05_http_fuzzer::{adresse, connecter, fuzzer, premier_cas, requetes_http};
use std::io::{BufRead, ErrorKind, Read};
use std::time::Duration;
use std::{env, process};

fn main() {
    let args: Vec<String> = env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let [hote, premier @ ..] = args.as_slice() else {
        eprintln!("Usage: exo05_http_fuzzer <hôte[:port]> [premier_cas]   (port 80 par défaut)");
        process::exit(1);
    };
    let adresse = adresse(hote, 80);
    let requetes = requetes_http();
    let resultat = premier_cas(premier.first()).and_then(|premier| {
        fuzzer(
            &requetes.each_ref().map(|requete| vec![requete]),
            premier,
            // Au-delà de 400 connexions par seconde, les ports locaux s'épuisent : chacun reste pris 60 s.
            Duration::from_millis(10),
            |_| connecter(&adresse),
            |flux| {
                let mut ligne = Vec::new();
                flux.take(10_000).read_until(b'\n', &mut ligne)?;
                if ligne.is_empty() { Err(ErrorKind::UnexpectedEof.into()) } else { Ok(ligne) }
            },
        )
    });
    if let Err(e) = resultat {
        eprintln!("Erreur: {e}");
        process::exit(1);
    }
}
