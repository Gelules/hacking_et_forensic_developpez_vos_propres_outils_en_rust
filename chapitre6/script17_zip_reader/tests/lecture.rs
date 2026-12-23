#![cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::io::{Cursor, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};
use zip::{write::SimpleFileOptions, AesMode, CompressionMethod, ZipWriter};

/// Archive d'entrées non compressées (nom, contenu, mot de passe ou chaîne vide), où « avant » est ensuite remplacé partout par « apres ».
fn archive(entrees: &[(&str, &[u8], &str)], avant: &[u8], apres: &[u8]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (nom, contenu, mdp) in entrees {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let options = if mdp.is_empty() { options } else { options.with_aes_encryption(AesMode::Aes256, mdp) };
        zip.start_file(*nom, options).unwrap();
        zip.write_all(contenu).unwrap();
    }
    let mut octets = zip.finish().unwrap().into_inner();
    assert_eq!(avant.len(), apres.len());
    for i in 0..octets.len() {
        if !avant.is_empty() && octets[i..].starts_with(avant) {
            octets[i..i + apres.len()].copy_from_slice(apres);
        }
    }
    octets
}

fn lit(nom: &[u8], archive: &[u8]) -> Output {
    let fichier = Path::new(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(nom));
    fs::write(&fichier, archive).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_script17_zip_reader")).arg(&fichier).output().unwrap();
    fs::remove_file(&fichier).unwrap();
    sortie
}

#[test]
fn contenus_rendus_en_entier() {
    let grand = b"0123456789\n".repeat(1200);
    let zip = archive(&[("latin1.txt", b"Pr\xe9sident", ""), ("grand.txt", &grand, ""), ("vide.txt", b"", "")], b"", b"");
    let attendu = [
        b"le fichier latin1.txt contient 9 octets.\nContenu: Pr\xe9sident\n",
        &b"le fichier grand.txt contient 13200 octets.\nContenu: "[..], &grand, b"\n",
        b"le fichier vide.txt contient 0 octets.\n",
    ].concat();
    for nom in [&b"entiers.zip"[..], b"entiers_\xe9.zip"] {
        let sortie = lit(nom, &zip);
        assert!(sortie.stdout == attendu, "{}", sortie.stdout.escape_ascii());
        assert!(sortie.status.success());
    }
}

#[test]
fn grosse_entree_tenue_une_seule_fois_en_memoire() {
    let fichier = Path::new(env!("CARGO_TARGET_TMPDIR")).join("grosse.zip");
    fs::write(&fichier, archive(&[("grosse.bin", &vec![0; 30 << 20], "")], b"", b"")).unwrap();
    // 52 Mio pour tout le processus : de quoi tenir 30 Mio, pas deux fois.
    let limite = [r#"ulimit -v 53248; exec "$0" "$1""#, env!("CARGO_BIN_EXE_script17_zip_reader")];
    let sortie = Command::new("sh").arg("-c").args(limite).arg(&fichier).output().unwrap();
    fs::remove_file(&fichier).unwrap();
    assert!(sortie.status.success(), "{}", String::from_utf8_lossy(&sortie.stderr));
}

#[test]
fn nom_utf8_sans_indicateur() {
    // La forme qu'écrit Python 2 : la crate ne pose pas l'indicateur UTF-8 sur un nom ASCII.
    let sortie = lit(b"python2.zip", &archive(&[("ABCDE.txt", b"x", "")], b"ABCDE", "été".as_bytes()));
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "le fichier été.txt contient 1 octets.\nContenu: x\n");
}

#[test]
fn entrees_illisibles_signalees() {
    let entrees: [(&str, &[u8], &str); 3] = [("abime.txt", b"INTACT", ""), ("secret.txt", b"x", "sesame"), ("sain.txt", b"oui", "")];
    let sortie = lit(b"illisibles.zip", &archive(&entrees, b"INTACT", b"ABIMEE"));
    let erreurs = String::from_utf8_lossy(&sortie.stderr);
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "le fichier sain.txt contient 3 octets.\nContenu: oui\n", "{erreurs}");
    assert!(erreurs.contains("abime.txt") && erreurs.contains("secret.txt"), "{erreurs}");
    assert_eq!(sortie.status.code(), Some(1));
}

#[test]
fn noms_en_double_signales() {
    let sortie = lit(b"double.zip", &archive(&[("a.txt", b"cache", ""), ("b.txt", b"visible", "")], b"b.txt", b"a.txt"));
    let erreurs = String::from_utf8_lossy(&sortie.stderr);
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "le fichier a.txt contient 7 octets.\nContenu: visible\n");
    assert!(erreurs.contains("double") && !sortie.status.success(), "{erreurs}");
}
