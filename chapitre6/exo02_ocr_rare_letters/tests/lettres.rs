use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn rares(fichier: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo02_ocr_rare_letters")).arg(fichier).output().unwrap()
}

#[test]
fn mot_cache_du_livre() {
    let sortie = rares(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ocr.txt"));
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "equality\n");
}

#[test]
fn une_lettre_accentuee_compte_pour_une_seule() {
    let fichier = Path::new(env!("CARGO_TARGET_TMPDIR")).join("accents.txt");
    // « é » deux fois, « è » une fois, en UTF-8 puis en latin-1.
    for texte in ["aébécèac".as_bytes(), b"a\xe9b\xe9c\xe8ac"] {
        fs::write(&fichier, texte).unwrap();
        assert_eq!(String::from_utf8_lossy(&rares(&fichier).stdout), "bè\n");
    }
    fs::remove_file(fichier).unwrap();
}

#[test]
fn fichier_absent_nomme() {
    let sortie = rares(Path::new("/absent.txt"));
    assert!(sortie.stderr.starts_with(b"/absent.txt: "), "{}", String::from_utf8_lossy(&sortie.stderr));
    assert_eq!(sortie.status.code(), Some(1));
}
