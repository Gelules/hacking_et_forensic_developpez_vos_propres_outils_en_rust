#![cfg(unix)]

use image::{ImageFormat, Rgb, RgbImage};
use std::ffi::OsStr;
use std::fs;
use std::io::Cursor;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("script14_{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn cover(w: u32, h: u32) -> RgbImage {
    RgbImage::from_fn(w, h, |x, y| Rgb([(x * 7 + y) as u8, (x + y * 5) as u8, (x * y) as u8]))
}

fn hide(dir: &Path, image_in: &[u8], message: &[u8], image_out: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_script14_stegano_encode"))
        .args([image_in, message, image_out.as_bytes()].map(OsStr::from_bytes))
        .current_dir(dir)
        .output()
        .unwrap()
}

/// Lecture du livre (p. 234) : bits de poids faible du rouge, un octet de longueur puis le message.
fn reveal(img: &RgbImage) -> Vec<u8> {
    let bits: String = img.pixels().map(|p| if p[0] % 2 == 1 { '1' } else { '0' }).collect();
    let byte = |k: usize| u8::from_str_radix(&bits[8 * k..8 * k + 8], 2).unwrap();
    (1..=usize::from(byte(0))).map(byte).collect()
}

#[test]
fn cache_le_message_dans_un_png_quel_que_soit_le_nom() {
    let dir = workdir("noms");
    let cover = cover(40, 30);
    // Un PNG mal nommé, un message en partie latin-1, une sortie au nom d'un format destructeur.
    let image_in = b"photo_\xe9t\xe9.gif";
    cover.save_with_format(dir.join(OsStr::from_bytes(image_in)), ImageFormat::Png).unwrap();
    let message = b"\xc3\xa9t\xc3\xa9 \xe9t\xe9";
    let out = hide(&dir, image_in, message, "sortie.jpg");
    assert!(out.status.success(), "{out:?}");

    let file = fs::read(dir.join("sortie.jpg")).unwrap();
    let hidden = image::load_from_memory_with_format(&file, ImageFormat::Png).unwrap().to_rgb8();
    assert_eq!(reveal(&hidden), message);
    let used = 8 + 8 * message.len();
    for (i, (before, after)) in cover.pixels().zip(hidden.pixels()).enumerate() {
        let red_mask = if i < used { 0xFE } else { 0xFF };
        assert_eq!(before.0[1..], after.0[1..]);
        assert_eq!(before[0] & red_mask, after[0] & red_mask);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuse_un_message_qui_ne_tient_pas() {
    let dir = workdir("capacite");
    cover(11, 8).save(dir.join("petite.png")).unwrap();
    cover(100, 100).save(dir.join("grande.png")).unwrap();
    // 88 pixels : 8 pour la longueur, 80 pour dix octets.
    for (image_in, longest) in [(&b"petite.png"[..], 10), (b"grande.png", 255)] {
        let out = hide(&dir, image_in, &vec![b'x'; longest + 1], "sortie.png");
        assert!(!out.stderr.is_empty() && out.stdout.is_empty(), "{out:?}");
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(!dir.join("sortie.png").exists());

        let message = vec![b'x'; longest];
        assert!(hide(&dir, image_in, &message, "sortie.png").status.success());
        assert_eq!(reveal(&image::open(dir.join("sortie.png")).unwrap().to_rgb8()), message);
        fs::remove_file(dir.join("sortie.png")).unwrap();
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn signale_une_lecture_ou_une_ecriture_impossible() {
    let dir = workdir("echec");
    cover(20, 20).save(dir.join("image.png")).unwrap();
    let mut jpeg = Cursor::new(Vec::new());
    cover(200, 200).write_to(&mut jpeg, ImageFormat::Jpeg).unwrap();
    let mut jpeg = jpeg.into_inner();
    // Une vignette Exif a sa propre marque de fin (FFD9), qui ne termine pas la photo.
    jpeg.splice(2..2, *b"\xff\xe1\x00\x06\xff\xda\xff\xd9");
    fs::write(dir.join("entiere.jpg"), &jpeg).unwrap();
    fs::write(dir.join("tronquee.jpg"), &jpeg[..jpeg.len() / 2]).unwrap();
    // Un dossier à la place du fichier de sortie : l'écriture échoue, même pour root.
    fs::create_dir(dir.join("dossier.png")).unwrap();
    for (image_in, image_out, culprit) in [
        ("absente.png", "sortie.png", "absente.png"),
        ("tronquee.jpg", "sortie.png", "tronquee.jpg"),
        ("image.png", "dossier.png", "dossier.png"),
    ] {
        let out = hide(&dir, image_in.as_bytes(), b"ENI", image_out);
        assert!(String::from_utf8_lossy(&out.stderr).contains(culprit), "{out:?}");
        assert_eq!(out.status.code(), Some(1), "{out:?}");
    }
    assert!(!dir.join("sortie.png").exists());
    assert!(hide(&dir, b"entiere.jpg", b"ENI", "sortie.png").status.success());
    fs::remove_dir_all(dir).unwrap();
}
