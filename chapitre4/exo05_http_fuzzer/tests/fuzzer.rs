use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

enum Reaction {
    Repond,
    /// La connexion se ferme sans réponse, le serveur continue.
    Ferme,
    /// La connexion reste ouverte sans réponse.
    Tait,
    /// Le serveur s'arrête.
    Tombe,
}
use Reaction::*;

/// Serveur qui réagit à chaque requête selon son rang. Rend son adresse et les requêtes reçues.
fn serveur(reagit: impl Fn(usize) -> Reaction + Send + 'static) -> (String, mpsc::Receiver<Vec<u8>>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let adresse = ecoute.local_addr().unwrap().to_string();
    let (envoi, recues) = mpsc::channel();
    thread::spawn(move || {
        for rang in 0.. {
            let (mut flux, _) = ecoute.accept().unwrap();
            // La requête est complète quand plus rien n'arrive.
            flux.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
            let mut requete = Vec::new();
            let _ = flux.read_to_end(&mut requete);
            let _ = envoi.send(requete);
            match reagit(rang) {
                Repond => drop(flux.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n")),
                Ferme => {}
                Tait => {
                    flux.set_read_timeout(None).unwrap();
                    let _ = flux.read(&mut [0]);
                }
                // Le port se ferme avant la connexion : le client ne peut plus en ouvrir d'autre.
                Tombe => return drop(ecoute),
            }
        }
    });
    (adresse, recues)
}

fn fuzz(args: &[&str]) -> (Option<i32>, String, String) {
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo05_http_fuzzer")).args(args).output().unwrap();
    let [stdout, stderr] = [sortie.stdout, sortie.stderr].map(|o| String::from_utf8(o).unwrap());
    (sortie.status.code(), stdout, stderr)
}

// Les derniers des 58 596 cas répètent le cookie 0, 500, … 4000, 4500 et 5000 fois.

#[test]
fn reprend_au_cas_demande_et_va_jusqu_au_dernier() {
    let (adresse, recues) = serveur(|_| Repond);
    let (code, stdout, stderr) = fuzz(&[&adresse, "58594"]);
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
    let cas: Vec<_> = stdout.lines().filter(|l| l.contains("400 Bad Request")).map(|l| l.split(',').next().unwrap()).collect();
    assert_eq!(cas, ["cas 58594/58596", "cas 58595/58596", "cas 58596/58596"], "{stdout}");
    for fois in [4000, 4500, 5000] {
        let cookies = "Cookie: auth=1234567890\r\n".repeat(fois + 1);
        assert_eq!(String::from_utf8(recues.recv().unwrap()).unwrap(), format!("GET / HTTP/1.1\r\n{cookies}\r\n"));
    }
}

#[test]
fn serveur_tombe_signale_avec_le_cas_en_cause_et_la_reprise() {
    // Au dernier cas, seule la vérification finale peut voir la chute, et il n'y a rien à reprendre.
    for (rang, fautif, reprise) in [(1, 58595, true), (2, 58596, false)] {
        let (adresse, _recues) = serveur(move |r| if r == rang { Tombe } else { Repond });
        let (code, stdout, stderr) = fuzz(&[&adresse, "58594"]);
        assert_eq!((code, stderr.as_str()), (Some(0), ""));
        assert!(stdout.contains(&format!("CRASH après le cas {fautif}/58596, HTTP COOKIE")), "{stdout}");
        assert_eq!(stdout.contains("reprendre au cas 58596"), reprise, "{stdout}");
    }
}

#[test]
fn cas_sans_reponse_comptes_sans_arreter() {
    let (adresse, _recues) = serveur(|rang| match rang {
        0 => Ferme,
        1 => Tait,
        _ => Repond,
    });
    let (code, stdout, _) = fuzz(&[&adresse, "58594"]);
    assert_eq!(code, Some(0));
    assert!(!stdout.contains("CRASH"), "{stdout}");
    let muets: Vec<_> = stdout.lines().filter(|l| l.contains("SANS RÉPONSE")).collect();
    assert_eq!(muets.len(), 2, "{stdout}");
    assert!(muets[0].starts_with("cas 58594/58596") && muets[0].ends_with("connexion fermée"), "{stdout}");
    assert!(muets[1].starts_with("cas 58595/58596") && muets[1].ends_with("en 5 s"), "{stdout}");
    assert!(stdout.ends_with("3 cas envoyés, dont 2 sans réponse.\n"), "{stdout}");
}

#[test]
fn erreurs_avant_le_premier_cas() {
    // Port 1 : aucun serveur n'y écoute.
    for (args, erreur) in [
        (&["127.0.0.1:1"][..], "127.0.0.1:1"),
        (&["127.0.0.1:1", "0"], "Premier cas invalide : 0"),
        (&["127.0.0.1:1", "dix"], "Premier cas invalide : dix"),
        (&["127.0.0.1:1", "58597"], "58596"),
        (&[], "Usage"),
    ] {
        let (code, stdout, stderr) = fuzz(args);
        assert_eq!(code, Some(1), "{args:?}");
        assert!(stderr.contains(erreur) && !stderr.contains("panicked"), "{args:?} : {stderr}");
        assert!(!stdout.contains("CRASH"), "{stdout}");
    }
}
