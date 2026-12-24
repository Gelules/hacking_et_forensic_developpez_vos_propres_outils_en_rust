use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy)]
enum Reaction {
    Repond,
    /// La connexion se ferme sans réponse, le serveur continue.
    Ferme,
    /// Ce début de réponse, parfois vide, puis plus rien : la connexion reste ouverte.
    Tait(&'static str),
    /// Le serveur s'arrête.
    Tombe,
}
use Reaction::*;

/// Serveur qui réagit à chaque requête selon son rang ; 0 est la vérification faite avant le premier cas.
/// Rend son adresse et les requêtes reçues. Il s'arrête après dix : un test en échec n'envoie pas tous les cas.
fn serveur(reagit: impl Fn(usize) -> Reaction + Send + 'static) -> (String, mpsc::Receiver<Vec<u8>>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let adresse = ecoute.local_addr().unwrap().to_string();
    let (envoi, recues) = mpsc::channel();
    thread::spawn(move || {
        for rang in 0..10 {
            let (mut flux, _) = ecoute.accept().unwrap();
            // La requête est complète quand plus rien n'arrive.
            flux.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
            let mut requete = Vec::new();
            let _ = flux.read_to_end(&mut requete);
            let _ = envoi.send(requete);
            match reagit(rang) {
                Repond => drop(flux.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n")),
                Ferme => {}
                Tait(debut) => {
                    flux.write_all(debut.as_bytes()).unwrap();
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
    let cookies = [4000, 4500, 5000].map(|fois| format!("GET / HTTP/1.1\r\n{}\r\n", "Cookie: auth=1234567890\r\n".repeat(fois + 1)));
    // Le serveur doit répondre à une requête valide avant le premier cas et après le dernier.
    let valide = ["GET /index.html HTTP/1.1\r\n\r\n".to_string()];
    let attendues = [&valide[..], &cookies, &valide].concat();
    let recues: Vec<_> = recues.try_iter().map(|r| String::from_utf8(r).unwrap()).collect();
    assert!(recues == attendues, "{} requêtes reçues", recues.len());
}

#[test]
fn serveur_tombe_signale_avec_le_cas_en_cause_et_la_reprise() {
    for (premier, rang, mort, fautif, reprise) in [
        ("1", 3, Tombe, "3/58596, HTTP VERBS POST : requête valide", "reprendre au cas 4."),
        // Mort derrière un relais, ou figé, il accepte encore les connexions.
        ("58594", 2, Ferme, "58595/58596, HTTP COOKIE", "reprendre au cas 58596."),
        // Au dernier cas, seule la vérification finale peut voir la chute, et il n'y a rien à reprendre.
        ("58594", 3, Tombe, "58596/58596, HTTP COOKIE", ""),
    ] {
        let (adresse, _recues) = serveur(move |r| if r < rang { Repond } else { mort });
        let (code, stdout, stderr) = fuzz(&[&adresse, premier]);
        assert_eq!((code, stderr.as_str()), (Some(0), ""));
        assert!(stdout.contains(&format!("CRASH après le cas {fautif}")) && stdout.contains(reprise), "{stdout}");
        assert_eq!(stdout.contains("reprendre"), !reprise.is_empty(), "{stdout}");
    }
}

#[test]
fn cas_sans_reponse_comptes_sans_arreter() {
    let (adresse, _recues) = serveur(|rang| match rang {
        1 => Ferme,
        3 => Tait(""),
        _ => Repond,
    });
    let (code, stdout, _) = fuzz(&[&adresse, "58594"]);
    assert_eq!(code, Some(0));
    assert!(!stdout.contains("CRASH"), "{stdout}");
    let muets: Vec<_> = stdout.lines().filter(|l| l.contains("SANS RÉPONSE")).collect();
    assert_eq!(muets.len(), 2, "{stdout}");
    assert!(muets[0].starts_with("cas 58594/58596") && muets[0].ends_with("(connexion fermée par le serveur)"), "{stdout}");
    assert!(muets[1].starts_with("cas 58595/58596") && muets[1].ends_with("(rien reçu en 5 s)"), "{stdout}");
    assert!(stdout.ends_with("3 cas envoyés, dont 2 sans réponse.\n"), "{stdout}");
}

#[test]
fn reponse_sans_fin_de_ligne_affichee() {
    let (adresse, _recues) = serveur(|rang| if rang == 1 { Tait("HTTP/1.1 500 BOUM") } else { Repond });
    let (code, stdout, _) = fuzz(&[&adresse, "58596"]);
    assert_eq!(code, Some(0));
    assert!(stdout.contains(" : « HTTP/1.1 500 BOUM »\n") && stdout.ends_with("1 cas envoyés, dont 0 sans réponse.\n"), "{stdout}");
}

#[test]
fn erreurs_avant_le_premier_cas() {
    let (muet, _recues) = serveur(|_| Ferme);
    // Port 1 : aucun serveur n'y écoute.
    for (args, erreur) in [
        (&[&*muet][..], "connexion fermée par le serveur"),
        (&["127.0.0.1:1"], "127.0.0.1:1"),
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
