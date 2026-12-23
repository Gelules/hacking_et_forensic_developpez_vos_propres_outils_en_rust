#![cfg(unix)]

use image::{ImageFormat, RgbImage};
use std::ffi::OsStr;
use std::fs;
use std::io::Cursor;
use std::os::unix::{ffi::OsStrExt, fs::symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("script02_{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn convert(dir: &Path, files: &[&OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_script02_convert_jpeg"))
        .args(files)
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn convertit_quel_que_soit_le_nom() {
    let dir = workdir("noms");
    let img = RgbImage::new(40, 30);
    let names = [&b"sans_extension"[..], b"png_nomme.gif", b"photo_\xe9t\xe9.png"].map(OsStr::from_bytes);
    for name in names {
        img.save_with_format(dir.join(name), ImageFormat::Png).unwrap();
    }

    let out = convert(&dir, &names);
    assert!(out.status.success(), "{out:?}");
    for name in names {
        let jpeg = fs::read(dir.join(name).with_extension("jpg")).unwrap();
        let decoded = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (40, 30));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn n_annonce_pas_une_conversion_ratee() {
    let dir = workdir("echec");
    let names = ["bloquee.png", "disque_plein.png", "suivante.png"];
    for name in names {
        RgbImage::new(40, 30).save(dir.join(name)).unwrap();
    }
    // Un dossier à la place du fichier de sortie : l'écriture échoue, même pour root.
    fs::create_dir(dir.join("bloquee.jpg")).unwrap();
    symlink("/dev/full", dir.join("disque_plein.jpg")).unwrap();

    let out = convert(&dir, &names.map(OsStr::new));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "suivante.png -> suivante.jpg\n");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("bloquee.png") && stderr.contains("disque_plein.png"), "{stderr}");
    assert_eq!(out.status.code(), Some(1));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuse_un_jpeg_tronque() {
    let dir = workdir("tronque");
    let mut jpeg = Cursor::new(Vec::new());
    RgbImage::new(200, 200).write_to(&mut jpeg, ImageFormat::Jpeg).unwrap();
    let mut jpeg = jpeg.into_inner();
    // Une vignette Exif a sa propre marque de fin (FFD9), qui ne termine pas la photo.
    jpeg.splice(2..2, *b"\xff\xe1\x00\x06\xff\xda\xff\xd9");
    fs::write(dir.join("moitie.jpeg"), &jpeg[..jpeg.len() - 100]).unwrap();
    // Certains téléphones ajoutent un film après la photo.
    fs::write(dir.join("photo_et_film.jpeg"), [&jpeg, &b"\xff\xda film"[..]].concat()).unwrap();

    let out = convert(&dir, &["moitie.jpeg", "photo_et_film.jpeg"].map(OsStr::new));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "photo_et_film.jpeg -> photo_et_film.jpg\n");
    assert!(!dir.join("moitie.jpg").exists());
    assert_eq!(out.status.code(), Some(1));
    fs::remove_dir_all(dir).unwrap();
}
