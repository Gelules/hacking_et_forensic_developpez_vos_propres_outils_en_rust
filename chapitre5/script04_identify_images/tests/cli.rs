#![cfg(unix)]

use image::{ImageFormat, RgbImage};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};

#[test]
fn identifie_les_images_et_signale_le_reste() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("script04_identify_images");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let run = |files: &[&[u8]]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_script04_identify_images"))
            .args(files.iter().map(|name| OsStr::from_bytes(name)))
            .current_dir(&dir)
            .output()
            .unwrap()
    };

    RgbImage::new(140, 140).save(dir.join("eni.jpeg")).unwrap();
    RgbImage::new(128, 128)
        .save_with_format(dir.join("eni.thumbnail"), ImageFormat::Jpeg)
        .unwrap();
    // Un en-tête seul, qui annonce 2 Go de pixels noirs ou blancs : l'outil ne doit pas les lire.
    fs::write(dir.join(OsStr::from_bytes(b"\xe9norme")), "P4 400000 40000\n").unwrap();
    let out = run(&[b"eni.jpeg", b"eni.thumbnail", b"\xe9norme"]);
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "eni.jpeg Jpeg 140x140 Rgb8\neni.thumbnail Jpeg 128x128 Rgb8\n\u{fffd}norme Pnm 400000x40000 L1\n"
    );
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");

    fs::write(dir.join("notes.txt"), "pas une image").unwrap();
    let out = run(&[b"absent.png", b"notes.txt", b"eni.jpeg"]);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "eni.jpeg Jpeg 140x140 Rgb8\n");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("absent.png") && stderr.contains("notes.txt"), "{stderr}");
    assert_eq!(out.status.code(), Some(1));

    fs::remove_dir_all(dir).unwrap();
}
