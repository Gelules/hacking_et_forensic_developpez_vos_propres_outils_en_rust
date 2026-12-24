//! L'outil est lancé contre un faux serveur MySQL, qui vérifie l'empreinte du mot de passe comme un vrai.

use mysql_common::scramble::scramble_native;
use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SEL: &[u8] = b"abcdefghijklmnopqrst";

fn envoie(flux: &mut TcpStream, numero: u8, corps: &[u8]) {
    flux.write_all(&[&[corps.len() as u8, (corps.len() >> 8) as u8, 0, numero], corps].concat()).unwrap();
}

fn recois(flux: &mut TcpStream) -> Vec<u8> {
    let mut entete = [0; 4];
    flux.read_exact(&mut entete).unwrap();
    let mut corps = vec![0; u16::from_le_bytes([entete[0], entete[1]]).into()];
    flux.read_exact(&mut corps).unwrap();
    corps
}

/// Accueille le client comme un serveur dont le compte root utilise cette `methode`, et rend sa réponse.
fn accueille(flux: &mut TcpStream, methode: &[u8]) -> Vec<u8> {
    let accueil: [&[u8]; 8] =
        [b"\x0a5.7.0\0\x01\0\0\0", &SEL[..8], b"\0\x09\x82\x21\x02\0\x48\0\x15", &[0; 10], &SEL[8..], b"\0", methode, b"\0"];
    envoie(flux, 0, &accueil.concat());
    recois(flux)
}

/// Refuse les connexions jusqu'à celle qui donne le bon mot de passe, et rend leur nombre.
fn faux_serveur(bon: &'static str) -> (u16, JoinHandle<usize>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = ecoute.local_addr().unwrap().port();
    let fil = thread::spawn(move || {
        for essai in 1.. {
            let mut flux = ecoute.accept().unwrap().0;
            let reponse = accueille(&mut flux, b"mysql_native_password");
            // 32 octets fixes, « root\0 » et une longueur précèdent l'empreinte
            if let Some(suite) = reponse[38..].strip_prefix(&scramble_native(SEL, bon.as_bytes()).unwrap()) {
                envoie(&mut flux, 2, b"\0\0\0\x02\0\0\0");
                // ce qu'un vrai serveur refuse, même avec le bon mot de passe
                assert!(suite.starts_with(b"mysql_native_password"), "base demandée : 1044 si le compte n'y a pas droit");
                assert!(reponse[2] & 0x40 != 0, "CLIENT_CAN_HANDLE_EXPIRED_PASSWORDS absent : 1862 si le mot de passe a expiré");
                assert_eq!(recois(&mut flux), b"\x01", "requête avant de quitter : 1820 si le mot de passe a expiré");
                return essai;
            }
            // 1045 ou 1698, selon le mode d'authentification du compte root
            let refus: &[u8] = if essai % 2 == 1 { b"\xff\x15\x04#28000refus" } else { b"\xff\xa2\x06#28000refus" };
            envoie(&mut flux, 2, refus);
        }
        unreachable!()
    });
    (port, fil)
}

/// Lance l'outil avec ce dictionnaire ; rend sa sortie et son rapport.
fn tp5(serveur: &str, dictionnaire: &[u8]) -> (Output, String) {
    let test = thread::current().name().unwrap().to_owned();
    // noms propres à chaque test, et qui ne sont pas en UTF-8
    let [dico, rapport] = [b".dico\xe9", b".rapp\xe9"].map(|fin| {
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(&[test.as_bytes(), fin].concat()))
    });
    fs::write(&dico, dictionnaire).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_tp5_mysql_bruteforce"))
        .arg(serveur)
        .args([&dico, &rapport])
        .output()
        .unwrap();
    let texte = fs::read_to_string(&rapport).unwrap_or_default();
    fs::remove_file(dico).unwrap();
    let _ = fs::remove_file(rapport);
    (sortie, texte)
}

/// Vérifie que l'outil trouve `bon` avec la dernière `entree` du dictionnaire, en une connexion par essai.
fn trouve(bon: &'static str, entree: &[u8]) {
    let (port, serveur) = faux_serveur(bon);
    let (sortie, _) = tp5(&format!("127.0.0.1:{port}"), &[b"faux\nautre\n", entree, b"\n"].concat());
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), format!("[+] Mot de passe trouvé: {bon}\n"), "{sortie:?}");
    assert_eq!(serveur.join().unwrap(), 3);
}

#[test]
fn une_seule_connexion_par_essai() {
    trouve("python", b"python");
}

#[test]
fn mot_de_passe_transmis_tel_quel() {
    for bon in ["a/b", "a?b", "a%41b", "tab\tici", "/etc", "a#b", "#abc", "p%40ss", "p@ss:w", "été", "a\\b"] {
        trouve(bon, bon.as_bytes());
    }
}

#[test]
fn dictionnaire_en_latin1() {
    trouve("été", b"\xe9t\xe9");
}

#[test]
fn espaces_finaux_retires() {
    trouve("python", b"python \t\r");
}

#[test]
fn localhost_vise_ipv4() {
    // port fermé : l'erreur nomme l'adresse essayée, quel que soit le fichier hosts de la machine
    let (_, rapport) = tp5("localhost:1", b"faux\n");
    assert!(rapport.contains("127.0.0.1:1"), "{rapport}");
}

#[test]
fn compte_refuse_devant_le_serveur() {
    let (port, _) = faux_serveur("python");
    let (sortie, _) = tp5(&format!("root@127.0.0.1:{port}"), b"python\n");
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("Serveur invalide"), "{sortie:?}");
}

#[test]
fn rapport_avec_les_refus_et_la_duree() {
    let (port, _) = faux_serveur("python");
    let (_, rapport) = tp5(&format!("127.0.0.1:{port}"), b"faux\nautre\npython\n");
    let lignes: Vec<&str> = rapport.lines().collect();
    assert_eq!(lignes.len(), 3, "{rapport}");
    assert!(lignes[0].contains("faux") && lignes[0].contains("1045"), "{rapport}");
    assert!(lignes[1].contains("autre") && lignes[1].contains("1698"), "{rapport}");
    assert!(lignes[2].starts_with("Mot de passe trouvé en ") && lignes[2].ends_with("s: python"), "{rapport}");
}

#[test]
fn panne_distinguee_d_un_refus() {
    let (port, _) = faux_serveur("python");
    let (refus, _) = tp5(&format!("127.0.0.1:{port}"), b"faux\nautre\n");
    assert!(refus.status.success(), "{refus:?}");
    assert_eq!(String::from_utf8_lossy(&refus.stdout), "[-] Mot de passe non trouvé\n");

    let sature = TcpListener::bind("127.0.0.1:0").unwrap();
    let port_sature = sature.local_addr().unwrap().port();
    thread::spawn(move || envoie(&mut sature.accept().unwrap().0, 0, b"\xff\x10\x04Too many connections"));
    // rien n'écoute sur le port 1
    for port in [port_sature, 1] {
        let (panne, rapport) = tp5(&format!("127.0.0.1:{port}"), b"faux\nautre\n");
        assert!(!panne.status.success(), "{panne:?}");
        assert!(panne.stdout.is_empty() && !panne.stderr.is_empty(), "{panne:?}");
        assert!(rapport.starts_with("Arrêt sur « faux »") && !rapport.contains("non trouvé"), "{rapport}");
    }
}

#[test]
fn mot_trop_long_pour_mysql8() {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = ecoute.local_addr().unwrap().port();
    let serveur = thread::spawn(move || {
        // refuse le premier mot reçu, accepte le deuxième
        for verdict in [&b"\xff\x15\x04#28000refus"[..], b"\0\0\0\x02\0\0\0"] {
            let mut flux = ecoute.accept().unwrap().0;
            accueille(&mut flux, b"caching_sha2_password");
            envoie(&mut flux, 2, b"\x01\x04"); // demande le mot chiffré
            recois(&mut flux);
            // clé de 2048 bits, comme celle que MySQL 8 se crée ; seule sa taille compte ici
            let cle = ["\x01-----BEGIN RSA PUBLIC KEY-----MIIBCgKCAQEA", &"/".repeat(340), "/wIDAQAB-----END RSA PUBLIC KEY-----"];
            envoie(&mut flux, 4, cle.concat().as_bytes());
            recois(&mut flux);
            envoie(&mut flux, 6, verdict);
        }
    });
    let [juste, long] = [213, 214].map(|n| "x".repeat(n));
    let (sortie, rapport) = tp5(&format!("127.0.0.1:{port}"), format!("{juste}\n{long}\npython\n").as_bytes());
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "[+] Mot de passe trouvé: python\n", "{sortie:?}");
    assert!(rapport.starts_with(&format!("Refusé: {juste} (")), "{rapport}");
    assert!(rapport.contains(&format!("\nTrop long, ignoré: {long}\n")), "{rapport}");
    serveur.join().unwrap();
}

#[test]
#[ignore = "dure 30 s"]
fn serveur_muet_signale() {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = ecoute.local_addr().unwrap().port();
    let serveur = thread::spawn(move || {
        let mut flux = ecoute.accept().unwrap().0;
        flux.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
        flux.read(&mut [0])
    });
    let (sortie, rapport) = tp5(&format!("127.0.0.1:{port}"), b"faux\n");
    serveur.join().unwrap().expect("l'outil attend encore après 40 s");
    assert_eq!(sortie.status.code(), Some(1), "{sortie:?}");
    assert!(rapport.starts_with("Arrêt sur « faux »"), "{rapport}");
}
