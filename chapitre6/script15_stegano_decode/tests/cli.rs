#![cfg(unix)]

use image::{ImageFormat, Rgb, RgbImage};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};

/// Écriture du livre (p. 233) : un octet de longueur puis le message, bit à bit dans le rouge.
fn image(w: u32, h: u32, length: u8, message: &[u8]) -> RgbImage {
    let bits: String = [&[length], message].concat().iter().map(|b| format!("{b:08b}")).collect();
    let mut bits = bits.chars();
    RgbImage::from_fn(w, h, |x, _| {
        let red = 2 * (x as u8 / 2);
        Rgb([if bits.next() == Some('1') { red + 1 } else { red }, 7, 9])
    })
}

fn decode(test: &str, img: &RgbImage) -> Output {
    // Un PNG au nom trompeur et non UTF-8.
    let name = [b"script15_", test.as_bytes(), b"_\xe9.jpg"].concat();
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(&name));
    img.save_with_format(&file, ImageFormat::Png).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_script15_stegano_decode"))
        .arg(&file)
        .output()
        .unwrap();
    fs::remove_file(file).unwrap();
    out
}

#[test]
fn rend_les_octets_du_message() {
    let message = b"\xc3\xa9t\xc3\xa9 en UTF-8, \xe9t\xe9 en latin-1";
    let out = decode("message", &image(20, 20, message.len() as u8, message));
    assert_eq!(out.stdout, [message, &b"\n"[..]].concat(), "{out:?}");
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn signale_un_message_incomplet() {
    // La longueur annonce onze octets, les 88 pixels n'en contiennent que dix.
    // Quatre pixels ne contiennent même pas la longueur.
    for img in [image(11, 8, 11, b"onze octets"), image(2, 2, 0, b"")] {
        let out = decode("incomplet", &img);
        assert!(out.stdout.is_empty() && !out.stderr.is_empty(), "{out:?}");
        assert_eq!(out.status.code(), Some(1), "{out:?}");
    }
}

#[test]
fn signale_un_fichier_absent() {
    let out = Command::new(env!("CARGO_BIN_EXE_script15_stegano_decode"))
        .arg("/dossier/absente.png")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("/dossier/absente.png"), "{out:?}");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}
