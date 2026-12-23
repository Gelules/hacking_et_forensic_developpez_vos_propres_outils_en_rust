#![cfg(unix)]

use image::{ImageFormat, RgbImage};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::{ffi::OsStrExt, fs::PermissionsExt};
use std::path::Path;
use std::process::{Command, Output};

// Un seul test : la fausse visionneuse est un script, qu'un fork concurrent pourrait tenir ouvert en écriture.
#[test]
fn decrit_et_montre_l_image() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("script01_image_info");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let viewer = dir.join("xdg-open");
    fs::write(&viewer, "#!/bin/sh\necho \"vue : $1\"\n").unwrap();
    fs::set_permissions(&viewer, fs::Permissions::from_mode(0o755)).unwrap();
    let run = |file: &OsStr| -> Output {
        Command::new(env!("CARGO_BIN_EXE_script01_image_info"))
            .arg(file)
            .current_dir(&dir)
            .env("PATH", &dir)
            .output()
            .unwrap()
    };

    let img = RgbImage::new(40, 30);
    for (name, format) in [
        (&b"sans_extension"[..], ImageFormat::Jpeg),
        (b"png_renomme.jpg", ImageFormat::Png),
        (b"-photo_\xe9t\xe9.png", ImageFormat::Png),
    ] {
        let name = OsStr::from_bytes(name);
        img.save_with_format(dir.join(name), format).unwrap();
        let out = run(name);
        let expected = format!(
            "{}: {format:?} 40x30 Rgb8\nvue : {}\n",
            name.display(),
            dir.join(name).display()
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{out:?}");
        assert!(out.status.success(), "{out:?}");
    }

    fs::write(dir.join("notes.txt"), "pas une image").unwrap();
    let out = run(OsStr::new("notes.txt"));
    assert!(out.stdout.is_empty() && !out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.status.code(), Some(1));

    // Une visionneuse qui échoue, puis aucune visionneuse.
    fs::write(&viewer, "#!/bin/sh\nexit 3\n").unwrap();
    for cause in ["xdg-open: exit status: 3", "xdg-open: No such file"] {
        let out = run(OsStr::new("sans_extension"));
        assert!(String::from_utf8_lossy(&out.stderr).contains(cause), "{out:?}");
        assert_eq!(out.status.code(), Some(1));
        let _ = fs::remove_file(&viewer);
    }

    fs::remove_dir_all(dir).unwrap();
}
