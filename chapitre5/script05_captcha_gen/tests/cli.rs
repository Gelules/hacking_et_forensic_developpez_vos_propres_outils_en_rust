#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Output};

/// Police valide mais sans aucun dessin : les tables obligatoires head, hhea et maxp.
fn empty_font() -> Vec<u8> {
    let mut font = b"\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00".to_vec();
    for (tag, offset, len) in [(b"head", 60u32, 54u32), (b"hhea", 114, 36), (b"maxp", 150, 6)] {
        font.extend([&tag[..], &[0; 4], &offset.to_be_bytes(), &len.to_be_bytes()].concat());
    }
    let mut tables = [0; 96];
    tables[18..20].copy_from_slice(&1000u16.to_be_bytes()); // unitsPerEm
    tables[58..60].copy_from_slice(&800u16.to_be_bytes()); // ascender
    tables[90..96].copy_from_slice(b"\x00\x00\x50\x00\x00\x01"); // version 0.5, un glyphe
    font.extend(tables);
    font
}

#[test]
fn charge_la_police_a_l_execution() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("script05_captcha_gen");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("invalide.ttf"), "pas une police").unwrap();
    fs::write(dir.join("vide.ttf"), empty_font()).unwrap();
    symlink("/dev/full", dir.join("disque_plein.jpg")).unwrap();
    let run = |output: &str, font: &str| -> Output {
        Command::new(env!("CARGO_BIN_EXE_script05_captcha_gen"))
            .args([output, font])
            .current_dir(&dir)
            .output()
            .unwrap()
    };

    for (output, font, culprit) in [
        ("captcha.jpg", "absente.ttf", "absente.ttf"),
        ("captcha.jpg", "invalide.ttf", "invalide.ttf"),
        ("disque_plein.jpg", "vide.ttf", "disque_plein.jpg"),
    ] {
        let out = run(output, font);
        assert!(String::from_utf8_lossy(&out.stderr).contains(culprit), "{out:?}");
        assert!(out.status.code() == Some(1) && out.stdout.is_empty(), "{out:?}");
    }
    assert!(!dir.join("captcha.jpg").exists());

    let out = run("captcha.jpg", "vide.ttf");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(image::image_dimensions(dir.join("captcha.jpg")).unwrap(), (300, 80));
    fs::remove_dir_all(dir).unwrap();
}
