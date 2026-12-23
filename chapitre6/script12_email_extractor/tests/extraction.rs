#![cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

/// Lance l'outil sur un fichier de ce contenu, précédé d'un fichier absent si demandé ; rend (adresses triées, erreurs, succès).
fn extrait(nom: &[u8], contenu: &[u8], absent: Option<&str>) -> (Vec<String>, String, bool) {
    let fichier = Path::new(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(nom));
    fs::write(&fichier, contenu).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_script12_email_extractor")).args(absent).arg(&fichier).output().unwrap();
    fs::remove_file(&fichier).unwrap();
    let mut adresses: Vec<String> = String::from_utf8_lossy(&sortie.stdout).lines().map(String::from).collect();
    adresses.sort();
    (adresses, String::from_utf8_lossy(&sortie.stderr).into_owned(), sortie.status.success())
}

#[test]
fn adresses_rendues_entieres() {
    let texte = "contact@mairie.paris, info@musee.museum, bob@exemple.photography, ...point@ex.fr et tiret-a.b@sous.domaine.gouv.fr.
root@localhost a@b.fr hélène.dupont@univ.fr, seb@x.com seb@x.com, rien : @ex.fr jean@ .";
    let (adresses, ..) = extrait(b"entieres.txt", texte.as_bytes(), None);
    assert_eq!(adresses, [
        "a@b.fr", "bob@exemple.photography", "contact@mairie.paris", "hélène.dupont@univ.fr", "info@musee.museum",
        "point@ex.fr", "root@localhost", "seb@x.com", "tiret-a.b@sous.domaine.gouv.fr",
    ]);
}

#[test]
fn contenu_puis_nom_non_utf8() {
    for nom in [&b"tresor.doc"[..], b"tr\xe9sor.doc"] {
        let (adresses, erreurs, succes) = extrait(nom, b"Pr\xe9sident : marie.curie@univ.fr\x00\xff\xfeespion@cible.net\x00", None);
        assert_eq!(adresses, ["espion@cible.net", "marie.curie@univ.fr"], "{erreurs}");
        assert!(succes);
    }
}

#[test]
fn fichier_absent_signale() {
    let (adresses, erreurs, succes) = extrait(b"present.txt", b"paul@asso.org", Some("/absent.txt"));
    assert_eq!(adresses, ["paul@asso.org"]);
    assert!(erreurs.contains("/absent.txt") && !succes, "{erreurs}");
}
