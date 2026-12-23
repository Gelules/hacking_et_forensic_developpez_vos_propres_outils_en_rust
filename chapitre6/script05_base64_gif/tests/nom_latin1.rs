#![cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};

fn encode(contenu: &[u8]) -> Output {
    let fichier = Path::new(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(b"image_\xe9.gif"));
    fs::write(&fichier, contenu).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_script05_base64_gif")).arg(&fichier).output().unwrap();
    fs::remove_file(&fichier).unwrap();
    sortie
}

#[test]
fn fichier_au_nom_non_utf8() {
    assert_eq!(encode(b"GIF89a\x00\xff").stdout, b"R0lGODlhAP8=\n");
    let refus = encode(b"\x89PNG");
    assert_eq!(refus.status.code(), Some(1), "{}", String::from_utf8_lossy(&refus.stderr));
    assert!(refus.stdout.is_empty());
}

#[test]
fn fichier_absent_nomme() {
    let sortie = Command::new(env!("CARGO_BIN_EXE_script05_base64_gif")).arg("/absent.gif").output().unwrap();
    assert!(sortie.stderr.starts_with(b"/absent.gif: "), "{}", String::from_utf8_lossy(&sortie.stderr));
    assert_eq!(sortie.status.code(), Some(1));
}
