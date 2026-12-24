#![cfg(unix)]

use image::{DynamicImage, ImageFormat, Rgb, Rgb32FImage, RgbImage};
use std::ffi::OsStr;
use std::fs;
use std::io::Cursor;
use std::os::unix::{ffi::OsStrExt, fs::symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("script03_{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn thumbnail(dir: &Path, files: &[&OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_script03_thumbnail"))
        .args(files)
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn reduit_sans_agrandir_ni_deformer() {
    let dir = workdir("tailles");
    let cases = [
        (&b"paysage_\xe9t\xe9.png"[..], (400, 300), (128, 96)),
        (b"sans_extension", (100, 800), (16, 128)),
        (b"petite.gif", (60, 40), (60, 40)),
    ]
    .map(|(name, size, expected)| (OsStr::from_bytes(name), size, expected));
    for (name, (w, h), _) in cases {
        RgbImage::new(w, h).save_with_format(dir.join(name), ImageFormat::Png).unwrap();
    }

    let out = thumbnail(&dir, &cases.map(|(name, ..)| name));
    assert!(out.status.success(), "{out:?}");
    for (name, _, expected) in cases {
        let jpeg = fs::read(dir.join(name).with_extension("thumbnail")).unwrap();
        let thumb = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).unwrap();
        assert_eq!((thumb.width(), thumb.height()), expected);
    }

    // Une vignette serait sa propre sortie : elle reste intacte.
    fs::write(dir.join("deja.thumbnail"), "original").unwrap();
    let out = thumbnail(&dir, &[OsStr::new("deja.thumbnail")]);
    assert!(out.status.success() && out.stdout.is_empty(), "{out:?}");
    assert_eq!(fs::read(dir.join("deja.thumbnail")).unwrap(), b"original");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn garde_les_couleurs_d_une_image_a_virgule_flottante() {
    let dir = workdir("flottante");
    let img = DynamicImage::from(Rgb32FImage::from_pixel(200, 200, Rgb([0.4, 0.2, 0.1])));
    img.save_with_format(dir.join("photo.tiff"), ImageFormat::Tiff).unwrap();

    let out = thumbnail(&dir, &[OsStr::new("photo.tiff")]);
    assert!(out.status.success(), "{out:?}");
    let jpeg = fs::read(dir.join("photo.thumbnail")).unwrap();
    let thumb = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).unwrap().to_rgb8();
    let color = thumb.get_pixel(64, 64).0;
    assert!(color.iter().zip([102, 51, 26]).all(|(c, expected)| c.abs_diff(expected) < 5), "{color:?}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn n_annonce_pas_une_vignette_ratee() {
    let dir = workdir("echec");
    let names = ["bloquee.png", "disque_plein.png", "suivante.png"];
    for name in names {
        RgbImage::new(40, 30).save(dir.join(name)).unwrap();
    }
    // Un dossier à la place du fichier de sortie : l'écriture échoue, même pour root.
    fs::create_dir(dir.join("bloquee.thumbnail")).unwrap();
    symlink("/dev/full", dir.join("disque_plein.thumbnail")).unwrap();

    let out = thumbnail(&dir, &names.map(OsStr::new));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "suivante.png -> suivante.thumbnail\n");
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
    let files = [
        ("coupe.jpeg", cut.to_vec()),
        ("coupe_puis_image.jpeg", [cut, &jpeg].concat()),
        ("coupe_puis_donnees.jpeg", [cut, b"\xff\x01\xff\xd9"].concat()),
        ("coupe_puis_zeros.jpeg", [cut, &[0; 5000]].concat()),
        // Un octet abîmé, mais aucune ligne perdue.
        ("abime.jpeg", [&jpeg[..jpeg.len() - 3], b"\x55\xff\xd9"].concat()),
        ("sans_marque_de_fin.jpeg", [&jpeg[..jpeg.len() - 2], b"texte ajoute"].concat()),
    ];
    for (name, data) in &files {
        fs::write(dir.join(name), data).unwrap();
    }

    let out = thumbnail(&dir, &files.map(|(name, _)| OsStr::new(name)));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "abime.jpeg -> abime.thumbnail\nsans_marque_de_fin.jpeg -> sans_marque_de_fin.thumbnail\n"
    );
    assert!(!dir.join("coupe.thumbnail").exists());
    assert_eq!(out.status.code(), Some(1));
    fs::remove_dir_all(dir).unwrap();
}
