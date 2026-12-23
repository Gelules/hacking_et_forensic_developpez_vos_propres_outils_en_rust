#![cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::io::{Cursor, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};
use zip::{write::SimpleFileOptions, AesMode, ZipWriter};

/// Faite par Info-ZIP, donc chiffrée comme dans le livre (ZipCrypto) : zip -X -0 -P $'pi\xf1ata' pinata.zip a.txt
const INFOZIP: &[u8] = b"PK\x03\x04\n\0\t\0\0\0\0\0!\\\xe5\xe8\xa2\\\x12\0\0\0\x06\0\0\0\x05\0\0\0a.txt\
    6\xd2\x86\xdc\x1aW\x97\x1e\xba\x1d\xa6\x89\x80\x8b\x94Q\xf7\xb2PK\x07\x08\xe5\xe8\xa2\\\x12\0\0\0\x06\0\0\0\
    PK\x01\x02\x1e\x03\n\0\t\0\0\0\0\0!\\\xe5\xe8\xa2\\\x12\0\0\0\x06\0\0\0\x05\0\0\0\0\0\0\0\0\0\0\0\xa4\x81\0\0\0\0a.txt\
    PK\x05\x06\0\0\0\0\x01\0\x01\x003\0\0\0E\0\0\0\0\0";

/// Archive d'entrées (nom, mot de passe AES ou chaîne vide pour une entrée en clair) ; « vide.txt » n'a pas de contenu.
fn archive(entrees: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (nom, mdp) in entrees {
        let options = SimpleFileOptions::default();
        let options = if mdp.is_empty() { options } else { options.with_aes_encryption(AesMode::Aes256, mdp) };
        zip.start_file(*nom, options).unwrap();
        zip.write_all(if *nom == "vide.txt" { b"" } else { b"contenu" }).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn essaie(nom: &[u8], archive: &[u8], dictionnaire: &[u8]) -> Output {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let zip = tmp.join(OsStr::from_bytes(&[nom, b".zip"].concat()));
    let mots = tmp.join(OsStr::from_bytes(&[nom, b".txt"].concat()));
    fs::write(&zip, archive).unwrap();
    fs::write(&mots, dictionnaire).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_script18_zip_bruteforce")).args([&zip, &mots]).output().unwrap();
    fs::remove_file(&zip).unwrap();
    fs::remove_file(&mots).unwrap();
    sortie
}

fn texte(octets: &[u8]) -> String {
    String::from_utf8_lossy(octets).into_owned()
}

#[test]
fn mot_puis_noms_non_utf8() {
    for nom in [&b"pinata"[..], b"pi\xf1ata"] {
        // « mot599 » passe l'octet de contrôle de ZipCrypto : seul le CRC du contenu l'écarte.
        let sortie = essaie(nom, INFOZIP, b"pinata\nmot599\ncaf\xe9\npi\xf1ata\n");
        assert!(sortie.stdout == b"password trouv\xc3\xa9: pi\xf1ata\n", "{}", texte(&[sortie.stdout, sortie.stderr].concat()));
        assert!(sortie.status.success());
    }
}

#[test]
fn espaces_du_mot_conserves() {
    let sortie = essaie(b"espaces", &archive(&[("a.txt", " mot de passe ")]), b"mot de passe\r\n mot de passe \r\n");
    assert_eq!(texte(&sortie.stdout), "password trouvé:  mot de passe \n");
}

#[test]
fn entree_fermee_a_ce_mot_sans_effet_sur_les_autres() {
    let sortie = essaie(b"deux", &archive(&[("clair.txt", ""), ("vide.txt", "vert"), ("un.txt", "bleu"), ("deux.txt", "rouge")]), b"vert\nbleu\nrouge\n");
    assert_eq!(texte(&sortie.stdout), "password trouvé: bleu\n");
    assert!(texte(&sortie.stderr).contains("un.txt"), "l'entrée essayée n'est pas nommée");
}

#[test]
fn fichier_illisible_nomme() {
    // /dev/null, vide, sert de dictionnaire, puis d'archive invalide.
    for (zip, mots, fautif) in [
        ("/absent.zip", "/dev/null", "/absent.zip: "),
        ("/dev/null", "/absent.txt", "/absent.txt: "),
        ("/dev/null", "/dev/null", "/dev/null: "),
    ] {
        let sortie = Command::new(env!("CARGO_BIN_EXE_script18_zip_bruteforce")).args([zip, mots]).output().unwrap();
        assert!(sortie.stderr.starts_with(fautif.as_bytes()), "{}", texte(&sortie.stderr));
        assert_eq!(sortie.status.code(), Some(1));
    }
}

#[test]
fn echecs_signales() {
    // Implode (méthode 6), que la crate ne sait pas lire : même le bon mot n'y est pas vérifiable.
    let mut implode = INFOZIP.to_vec();
    implode[79] = 6;
    for (nom, zip, mots, cause) in [
        (&b"absent"[..], INFOZIP, &b"pinata\nautre\n"[..], "non trouvé"),
        (b"clair", &archive(&[("a.txt", "")]), b"autre", "aucune entrée"),
        (b"vide", &archive(&[]), b"autre", "aucune entrée"),
        (b"implode", &implode, b"pi\xf1ata", "not supported"),
    ] {
        let sortie = essaie(nom, zip, mots);
        assert_eq!((texte(&sortie.stdout).as_str(), sortie.status.code()), ("", Some(1)), "{}", texte(nom));
        assert!(texte(&sortie.stderr).contains(cause), "{}", texte(&sortie.stderr));
    }
}
