use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Réponse à une commande ; sans réponse, le serveur s'arrête.
type Reaction = Option<&'static str>;

/// Serveur qui traite chaque read() comme une commande. Rend son adresse et les commandes reçues.
/// Il s'arrête après dix sessions : un test en échec ne déroule pas les centaines de cas suivants.
fn serveur(
    banniere: &'static [u8],
    mut reagit: impl FnMut(&str) -> Reaction + Send + 'static,
) -> (String, Arc<Mutex<Vec<String>>>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let adresse = ecoute.local_addr().unwrap().to_string();
    let commandes = Arc::new(Mutex::new(Vec::new()));
    let recues = commandes.clone();
    thread::spawn(move || {
        for _ in 0..10 {
            let (mut flux, _) = ecoute.accept().unwrap();
            flux.write_all(banniere).unwrap();
            let mut tampon = [0; 4096];
            while let Ok(taille @ 1..) = flux.read(&mut tampon) {
                let commande = String::from_utf8_lossy(&tampon[..taille]).to_string();
                let reaction = reagit(&commande);
                recues.lock().unwrap().push(commande);
                // Le port se ferme avant la connexion : le client ne peut plus en ouvrir d'autre.
                let Some(reponse) = reaction else { return drop(ecoute) };
                // Une écriture peut échouer si le client est déjà parti : la session suivante continue.
                let _ = flux.write_all(format!("{reponse}\r\n").as_bytes());
            }
        }
    });
    (adresse, commandes)
}

fn sain(commande: &str) -> Reaction {
    Some(match commande.split(' ').next().unwrap() {
        "USER" => "331 mot de passe",
        "PASS" => "230 connecte",
        "MKD" | "CWD" | "STOR" => "550 refuse",
        _ => "500 commande inconnue",
    })
}

fn fuzz(args: &[&str]) -> (Option<i32>, String, String) {
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo06_ftp_fuzzer")).args(args).output().unwrap();
    let [stdout, stderr] = [sortie.stdout, sortie.stderr].map(|o| String::from_utf8(o).unwrap());
    (sortie.status.code(), stdout, stderr)
}

// Cas du livre (p. 203) : 47 pour USER, 47 pour PASS, 1123 pour chaque autre commande.

#[test]
fn va_jusqu_au_dernier_des_1217_cas() {
    let (adresse, commandes) = serveur(b"220 pret\r\n", sain);
    let debut = Instant::now();
    let (code, stdout, stderr) = fuzz(&[&adresse, "ftp", "ftp", "1214"]);
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
    // 250 ms avant chacune des six sessions.
    assert!(debut.elapsed() >= Duration::from_millis(1500));
    // Le serveur doit répondre à une requête valide avant le premier cas et après le dernier.
    let mut attendues = vec!["USER ftp\r\n".to_string()];
    for (fois, fin) in [(100, ""), (2, "\u{fffd}"), (10, "\u{fffd}"), (100, "\u{fffd}")] {
        attendues.extend(["USER ftp\r\n".into(), "PASS ftp\r\n".into(), format!("STOR {}{fin}\r\n", "AAAA".repeat(fois))]);
    }
    attendues.push("USER ftp\r\n".into());
    assert_eq!(*commandes.lock().unwrap(), attendues);
    assert!(stdout.contains("cas 1217/1217, USER -> PASS -> STOR"), "{stdout}");
    assert!(stdout.contains("(401 octet(s)) : « 550 refuse »"), "{stdout}");
    assert!(stdout.ends_with("4 cas envoyés, dont 0 sans réponse.\n"), "{stdout}");
}

#[test]
fn fuzze_user_puis_pass_puis_chaque_commande() {
    let user = format!("USER{}ftp\r\n", "\r\n".repeat(512));
    let pass = format!("PASS{}eni\r\n", "\r\n".repeat(512));
    let mkd = format!("MKD {}\u{fffd}\r\n", "AAAA".repeat(100));
    // Premier cas, cas fatal, et commandes reçues : dernier cas d'une requête, puis premier de la suivante.
    for (premier, fatal, chemin, attendues) in [
        ("47", "PASS  eni\r\n", "cas 48/2340, USER -> PASS :", vec![&*user, "USER ftp\r\n", "PASS  eni\r\n"]),
        ("94", "MKD  AAAA\r\n", "cas 95/2340, USER -> PASS -> MKD :", vec!["USER ftp\r\n", &pass, "USER ftp\r\n", "PASS eni\r\n", "MKD  AAAA\r\n"]),
        ("1217", "CWD  AAAA\r\n", "cas 1218/2340, USER -> PASS -> CWD :", vec!["USER ftp\r\n", "PASS eni\r\n", &mkd, "USER ftp\r\n", "PASS eni\r\n", "CWD  AAAA\r\n"]),
    ] {
        let (adresse, commandes) = serveur(b"220 pret\r\n", move |c| if c == fatal { None } else { sain(c) });
        let (code, stdout, stderr) = fuzz(&[&adresse, "ftp", "eni", premier, "MKD", "CWD"]);
        assert_eq!((code, stderr.as_str()), (Some(0), ""));
        assert_eq!(commandes.lock().unwrap()[1..], attendues);
        assert!(stdout.contains(&format!("CRASH après le {chemin}")), "{stdout}");
    }
}

#[test]
fn session_refusee_est_une_erreur_et_pas_une_chute() {
    const REFUS: &str = "530-Login \x1b[2Jincorrect\r\n Le motif, sur une autre ligne, dépasse les soixante octets d'un aperçu.\r\n530 Fin";
    let mut connexions = 0;
    let (adresse, _commandes) = serveur(b"220 pret\r\n", move |commande| {
        connexions += (commande == "PASS s:cret\r\n") as u32;
        if connexions == 2 { Some(REFUS) } else { sain(commande) }
    });
    let (code, stdout, stderr) = fuzz(&[&adresse, "eni", "s:cret", "1214"]);
    assert_eq!(code, Some(1));
    assert!(!stdout.contains("CRASH"), "{stdout}");
    // Le motif est entier, et le terminal ne reçoit pas l'ordre de s'effacer.
    assert!(stderr.contains(&format!("« {} »", REFUS.as_bytes().escape_ascii())) && stderr.contains("cas 1214/1217"), "{stderr}");
}

#[test]
fn reponse_503_acceptee_seulement_si_user_a_ouvert_la_session() {
    let (adresse, _commandes) = serveur(b"220 pret\r\n", |commande| match commande {
        "USER ftp\r\n" => Some("230 connecte"),
        "PASS ftp\r\n" => Some("503 deja connecte"),
        _ => sain(commande),
    });
    let (code, stdout, stderr) = fuzz(&[&adresse, "ftp", "ftp", "1217"]);
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
    assert!(stdout.contains("« 550 refuse »"), "{stdout}");
    // FileZilla Server répond ainsi à un client sans TLS.
    let (adresse, _commandes) = serveur(b"220 pret\r\n", |_| Some("503 Use AUTH first."));
    let (code, _, stderr) = fuzz(&[&adresse, "ftp", "ftp", "1217"]);
    assert!(code == Some(1) && stderr.contains("503 Use AUTH first."), "{stderr}");
}

#[test]
fn banniere_latin1_de_plusieurs_lignes_lue_en_entier() {
    let banniere = b"220-Serveur pr\xeat\r\n220-deux\r\n2200 fichiers\r\nles quatre\r\n220 cinq\r\n";
    let (code, stdout, _) = fuzz(&[&serveur(banniere, sain).0, "ftp", "ftp", "1217"]);
    assert_eq!(code, Some(0));
    assert!(stdout.contains("« 550 refuse »"), "{stdout}");
}

#[test]
fn erreurs_avant_le_premier_cas() {
    // Port 1 : aucun serveur n'y écoute.
    for (args, erreur) in [
        (&["127.0.0.1:1"][..], "127.0.0.1:1"),
        (&["127.0.0.1:1", "ftp", "ftp", "0"], "Premier cas invalide : 0"),
        (&["127.0.0.1:1", "ftp", "ftp", "1218"], "1217"),
        (&[], "Usage"),
    ] {
        let (code, stdout, stderr) = fuzz(args);
        assert_eq!(code, Some(1), "{args:?}");
        assert!(stderr.contains(erreur) && !stderr.contains("panicked"), "{args:?} : {stderr}");
        assert!(!stdout.contains("CRASH"), "{stdout}");
    }
}
