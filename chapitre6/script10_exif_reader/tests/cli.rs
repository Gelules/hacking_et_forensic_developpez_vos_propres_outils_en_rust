#![cfg(unix)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};

const ASCII: u16 = 2;
const SHORT: u16 = 3;

/// TIFF petit-boutiste : en-tête, `data` à la position 8, puis un bloc IFD par élément de `ifds`.
/// Un champ : étiquette, type, nombre de valeurs, puis la valeur ou sa position.
fn tiff(data: &[u8], ifds: &[&[(u16, u16, u32, u32)]]) -> Vec<u8> {
    let mut next = 8 + data.len() as u32;
    let mut out = [&b"II*\0"[..], &next.to_le_bytes(), data].concat();
    for (i, fields) in ifds.iter().enumerate() {
        out.extend((fields.len() as u16).to_le_bytes());
        for (tag, kind, count, value) in *fields {
            out.extend([tag.to_le_bytes(), kind.to_le_bytes()].concat());
            out.extend([count.to_le_bytes(), value.to_le_bytes()].concat());
        }
        next += 2 + 12 * fields.len() as u32 + 4;
        let last = i + 1 == ifds.len();
        out.extend(if last { 0 } else { next }.to_le_bytes());
    }
    out
}

fn run(test: &str, content: &[u8]) -> Output {
    let name = [b"script10_", test.as_bytes(), b"_\xe9.tiff"].concat();
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(&name));
    fs::write(&file, content).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_script10_exif_reader"))
        .arg(&file)
        .output()
        .unwrap();
    fs::remove_file(file).unwrap();
    out
}

#[track_caller]
fn check(out: &Output, stdout: &str, stderr: &str, code: i32) {
    assert_eq!(String::from_utf8_lossy(&out.stdout), stdout, "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).starts_with(stderr), "{out:?}");
    assert_eq!(out.stderr.is_empty(), stderr.is_empty(), "{out:?}");
    assert_eq!(out.status.code(), Some(code), "{out:?}");
}

#[test]
fn ignore_les_champs_de_la_miniature() {
    let photo = tiff(b"", &[&[(0x112, SHORT, 1, 1)], &[(0x112, SHORT, 1, 6)]]);
    check(&run("miniature", &photo), "Orientation: row 0 at top and column 0 at left\n", "", 0);
}

#[test]
fn lit_les_champs_autour_d_un_champ_abime() {
    let photo = tiff(b"", &[&[(0x10f, ASCII, 6, 9999), (0x112, SHORT, 1, 1)]]);
    check(
        &run("abime", &photo),
        "Orientation: row 0 at top and column 0 at left\n",
        "Lecture EXIF partielle",
        1,
    );
}

#[test]
fn affiche_les_accents_sans_rien_perdre() {
    // Artist : deux textes en UTF-8, dont une séquence de terminal. Copyright : du latin-1, puis de l'UTF-8.
    let texts = b"2009:08:07 06:05:04\0H\xc3\xa9l\xc3\xa8ne\x1b[2J\0Luc\0\xa9 ENI\0\xc3\x89ditions\0";
    let photo = tiff(texts, &[&[(0x132, ASCII, 20, 8), (0x13b, ASCII, 17, 28), (0x8298, ASCII, 16, 45)]]);
    check(
        &run("accents", &photo),
        "DateTime: 2009-08-07 06:05:04\n\
         Artist: \"Hélène\\u{1b}[2J\", \"Luc\"\n\
         Copyright: \"\\xa9 ENI\", \"Éditions\"\n",
        "",
        0,
    );
}

#[test]
fn distingue_l_absence_d_exif_d_une_lecture_impossible() {
    check(&run("jpeg_nu", b"\xff\xd8\xff\xd9"), "", "Pas de données EXIF", 1);
    check(&run("texte", b"pas une image"), "", "Lecture EXIF impossible", 1);
}
