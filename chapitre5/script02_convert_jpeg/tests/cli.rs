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

    // Un .jpg serait sa propre sortie : il reste intact.
    fs::write(dir.join("deja.jpg"), "original").unwrap();
    let out = convert(&dir, &[OsStr::new("deja.jpg")]);
    assert!(out.status.success() && out.stdout.is_empty(), "{out:?}");
    assert_eq!(fs::read(dir.join("deja.jpg")).unwrap(), b"original");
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
    // Plus large que les 16 384 pixels admis par défaut par zune-jpeg.
    RgbImage::new(17_000, 16).write_to(&mut jpeg, ImageFormat::Jpeg).unwrap();
    let mut jpeg = jpeg.into_inner();
    // Une vignette Exif a sa propre marque de fin (FFD9), qui ne termine pas la photo.
    jpeg.splice(2..2, *b"\xff\xe1\x00\x06\xff\xda\xff\xd9");
    let cut = &jpeg[..jpeg.len() - 100];
    // Le même en progressif (SOF2), réduit au premier coefficient de chaque bloc.
    let mut progressive = cut.to_vec();
    let sof = cut.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    let sos = cut.windows(2).rposition(|w| w == [0xFF, 0xDA]).unwrap();
    progressive[sof + 1] = 0xC2;
    progressive[sos + 12] = 0;
    let files = [
        ("coupe.jpeg", cut.to_vec()),
        ("coupe_puis_image.jpeg", [cut, &jpeg].concat()),
        ("coupe_puis_donnees.jpeg", [cut, b"\xff\x01\xff\xd9"].concat()),
        ("coupe_puis_zeros.jpeg", [cut, &[0; 5000]].concat()),
        ("progressif_puis_image.jpeg", [&progressive[..], b"\xff\xd8\x00\x02\xff\xd9"].concat()),
        // Un octet abîmé, mais aucune ligne perdue.
        ("abime.jpeg", [&jpeg[..jpeg.len() - 3], b"\x55\xff\xd9"].concat()),
        // Certains téléphones ajoutent un film après la photo.
        ("photo_et_film.jpeg", [&jpeg[..], b"\xff\xda film"].concat()),
        ("sans_marque_de_fin.jpeg", [&jpeg[..jpeg.len() - 2], b"texte ajoute"].concat()),
    ];
    for (name, data) in &files {
        fs::write(dir.join(name), data).unwrap();
    }

    let out = convert(&dir, &files.map(|(name, _)| OsStr::new(name)));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "abime.jpeg -> abime.jpg\nphoto_et_film.jpeg -> photo_et_film.jpg\n\
         sans_marque_de_fin.jpeg -> sans_marque_de_fin.jpg\n"
    );
    assert!(!dir.join("coupe.jpg").exists());
    assert_eq!(out.status.code(), Some(1));
    fs::remove_dir_all(dir).unwrap();
}
