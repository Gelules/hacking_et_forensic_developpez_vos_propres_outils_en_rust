#![cfg(unix)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};

type Frame<'a> = (&'a [u8; 4], &'a [u8]);

/// Étiquette ID3v2.`version` placée en tête du fichier. Tout tient en moins de 128 octets,
/// donc les tailles s'écrivent de la même façon en 2.3 et en 2.4.
fn id3v2(version: u8, frames: &[Frame]) -> Vec<u8> {
    let body: Vec<u8> = frames
        .iter()
        .flat_map(|(id, data)| [&id[..], &[0, 0, 0, data.len() as u8, 0, 0], data].concat())
        .collect();
    assert!(body.len() < 128);
    [b"ID3", &[version, 0, 0, 0, 0, 0, body.len() as u8][..], &body].concat()
}

fn run(test: &str, content: &[u8]) -> Output {
    let name = [b"script09_", test.as_bytes(), b"_\xe9.mp3"].concat();
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(&name));
    fs::write(&file, content).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_script09_mp3_metadata"))
        .arg(&file)
        .output()
        .unwrap();
    fs::remove_file(file).unwrap();
    out
}

#[track_caller]
fn check(out: &Output, stdout: &str, code: i32) {
    assert_eq!(String::from_utf8_lossy(&out.stdout), stdout, "{out:?}");
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert_eq!(out.stderr.is_empty(), code == 0, "{out:?}");
}

#[test]
fn lit_l_id3v1_de_la_capture_du_livre() {
    // Les 128 derniers octets : champs de 30 octets en latin-1, puis l'année.
    let mut tag = b"son TAG".to_vec();
    for field in [&b"Exode"[..], b"\xc9dith", b"Derni\xe8res Balises (Avant Mutat"] {
        tag.extend(field);
        tag.resize(tag.len() + 30 - field.len(), 0);
    }
    tag.extend(b"1981");
    tag.resize(4 + 128, 0);
    check(
        &run("v1", &tag),
        "Artiste: Édith\nAlbum: Dernières Balises (Avant Mutat\nTitre: Exode\nAnnée: 1981\n",
        0,
    );
}

#[test]
fn garde_la_barre_du_nom_en_id3v2_3() {
    let tag = id3v2(3, &[(b"TPE1", b"\0AC/DC"), (b"TALB", b"\0Back"), (b"TIT2", b"\0Bells"), (b"TYER", b"\x001980")]);
    check(&run("v23", &tag), "Artiste: AC/DC\nAlbum: Back\nTitre: Bells\nAnnée: 1980\n", 0);
}

#[test]
fn affiche_l_annee_et_tous_les_artistes_en_id3v2_4() {
    let tag = id3v2(4, &[(b"TPE1", b"\x03Alice\0Bob"), (b"TALB", b"\x031\0"), (b"TIT2", b"\x03T"), (b"TDRC", b"\x031999-05-01")]);
    check(&run("v24", &tag), "Artiste: Alice/Bob\nAlbum: 1\nTitre: T\nAnnée: 1999\n", 0);
}

#[test]
fn affiche_les_etiquettes_lues_avant_une_trame_abimee() {
    let tag = id3v2(3, &[(b"TPE1", b"\0Alice"), (b"COMM", b"\0"), (b"TALB", b"\0Perdu")]);
    check(&run("abime", &tag), "Artiste: Alice\nAlbum: inconnu\nTitre: inconnu\n", 1);
}

#[test]
fn signale_une_etiquette_lue_vide() {
    // Un en-tête étendu ID3v2.3 de dix octets, placé avant les trames.
    let mut extended = id3v2(3, &[(b"TPE1", b"\0Alice")]);
    extended[5] = 0x40;
    extended[9] += 10;
    extended.splice(10..10, [0, 0, 0, 6, 0, 0, 0, 0, 0, 0]);
    for (test, tag) in [("etendu", extended), ("vide", id3v2(3, &[]))] {
        check(&run(test, &tag), "Artiste: inconnu\nAlbum: inconnu\nTitre: inconnu\n", 1);
    }
}

#[test]
fn echoue_sans_etiquette() {
    check(&run("nu", b"du son, sans etiquette"), "", 1);
}
