#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Output};

/// Police dont tous les caractères sont un carré plein de 600 unités de côté.
fn square_font() -> Vec<u8> {
    let mut head = [0; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes()); // unitsPerEm
    let mut hhea = [0; 36];
    hhea[4..6].copy_from_slice(&800u16.to_be_bytes()); // ascender
    // Un contour de quatre points : le cadre, puis les écarts en x et en y (0x258 = 600, 0xfda8 = -600).
    let glyf = b"\0\x01\0\0\0\0\x02\x58\x02\x58\0\x03\0\0\x01\x01\x01\x01\0\0\x02\x58\0\0\xfd\xa8\0\0\0\0\x02\x58\0\0";
    let tables: [(&[u8], &[u8]); 5] =
        [(b"glyf", glyf), (b"head", &head), (b"hhea", &hhea), (b"loca", b"\0\0\0\x11"), (b"maxp", b"\0\0\x50\0\0\x01")];
    let mut font = b"\0\x01\0\0\0\x05\0\0\0\0\0\0".to_vec();
    let mut offset = 12 + 16 * tables.len();
    for (tag, data) in tables {
        font.extend([tag, &[0; 4], &(offset as u32).to_be_bytes(), &(data.len() as u32).to_be_bytes()].concat());
        offset += data.len();
    }
    font.extend(tables.iter().flat_map(|(_, data)| *data));
    font
}

#[test]
fn charge_la_police_a_l_execution() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("script05_captcha_gen");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("invalide.ttf"), "pas une police").unwrap();
    fs::write(dir.join("carre.ttf"), square_font()).unwrap();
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
        ("disque_plein.jpg", "carre.ttf", "disque_plein.jpg"),
    ] {
        let out = run(output, font);
        assert!(String::from_utf8_lossy(&out.stderr).contains(culprit), "{out:?}");
        assert!(out.status.code() == Some(1) && out.stdout.is_empty(), "{out:?}");
    }
    assert!(!dir.join("captcha.jpg").exists());

    let out = run("captcha.bmp", "carre.ttf");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout.len(), "Captcha saved to captcha.bmp (text: ABCDEF)\n".len(), "{out:?}");
    let img = image::open(dir.join("captcha.bmp")).unwrap().to_rgb8();
    assert_eq!(img.dimensions(), (300, 80));
    // Six carrés de 30 pixels de côté, et 500 pixels de bruit au plus.
    assert!(img.pixels().filter(|p| p.0 != [220, 210, 190]).count() > 5000);
    fs::remove_dir_all(dir).unwrap();
}
