#![cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::os::unix::{ffi::OsStrExt, fs::symlink};
use std::path::Path;
use std::process::{Command, Output};

/// Crée ces fichiers vides sous « racine », puis lance l'outil avec ces arguments depuis le dossier parent.
fn liste(nom: &str, fichiers: &[&[u8]], prepare: impl Fn(&Path), args: &[&str]) -> Output {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("script16_{nom}"));
    let _ = fs::remove_dir_all(&dir);
    let racine = dir.join("racine");
    fs::create_dir_all(racine.join("sous")).unwrap();
    for fichier in fichiers {
        fs::write(racine.join(OsStr::from_bytes(fichier)), "").unwrap();
    }
    prepare(&racine);
    let sortie = Command::new(env!("CARGO_BIN_EXE_script16_file_walker")).args(args).current_dir(&dir).output().unwrap();
    fs::remove_dir_all(&dir).unwrap();
    sortie
}

fn texte(octets: &[u8]) -> String {
    octets.escape_ascii().to_string().replace("\\n", "\n")
}

#[test]
fn motifs_du_livre_dans_son_ordre() {
    let fichiers: [&[u8]; 6] = [b"zebre.txt", b"a.txt", b"page.htm", b"b.py", b"sous/c.htm", b"sous/b.htm"];
    for motifs in [&["racine", "*.txt;*.htm"][..], &["racine", "*.txt", "?.htm;page.*"]] {
        let sortie = liste("motifs", &fichiers, |_| (), motifs);
        assert_eq!(texte(&sortie.stdout), "racine/a.txt\nracine/page.htm\nracine/zebre.txt\nracine/sous/b.htm\nracine/sous/c.htm\n");
        assert!(sortie.status.success());
    }
}

#[test]
fn nom_non_utf8_rendu_tel_quel() {
    let sortie = liste("latin1", &[b"caf\xe9.py", b"caf\xe9.txt"], |_| (), &["racine"]);
    assert_eq!(texte(&sortie.stdout), "racine/caf\\xe9.py\n");
}

#[test]
fn tout_ce_qui_n_est_pas_un_dossier_est_liste() {
    let sortie = liste("speciaux", &[b"a.py"], |racine| {
        symlink("absent", racine.join("casse.py")).unwrap();
        assert!(Command::new("mkfifo").arg(racine.join("tube.py")).status().unwrap().success());
        symlink(".", racine.join("dossier.py")).unwrap();
    }, &["racine"]);
    assert_eq!(texte(&sortie.stdout), "racine/a.py\nracine/casse.py\nracine/tube.py\n");
}

#[test]
fn motif_invalide_et_dossier_absent_signales() {
    for (args, cause) in [(["racine", "*.txt;***"], "***"), (["absent", "*.txt"], "absent")] {
        let sortie = liste("erreurs", &[b"a.txt"], |_| (), &args);
        let erreurs = String::from_utf8_lossy(&sortie.stderr);
        assert_eq!(sortie.status.code(), Some(1), "{cause}");
        assert!(erreurs.contains(cause) && sortie.stdout.is_empty(), "{erreurs}");
    }
}
