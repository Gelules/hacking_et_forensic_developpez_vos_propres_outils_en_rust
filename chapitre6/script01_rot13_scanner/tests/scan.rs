#![cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::os::unix::{ffi::OsStrExt, fs::symlink};
use std::path::Path;
use std::process::Command;
use std::thread;

// « rendez vous ce soir » en ROT13
const SECRET: &[u8] = b"eraqrm ibhf pr fbve\n";
const DICTIONNAIRE: &[u8] = b"rendez\nvous\nce\nsoir\n";

/// Prépare un dossier, y lance l'outil et rend (lignes triées, erreurs, succès).
fn scanne(nom: &str, dictionnaire: &[u8], cible: &OsStr, prepare: impl Fn(&Path)) -> (Vec<String>, String, bool) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(nom);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("dictionnaire"), dictionnaire).unwrap();
    prepare(&dir);
    let sortie = Command::new(env!("CARGO_BIN_EXE_script01_rot13_scanner")).arg(cible).current_dir(&dir).output().unwrap();
    fs::remove_dir_all(&dir).unwrap();
    let mut lignes: Vec<String> = String::from_utf8_lossy(&sortie.stdout).lines().map(String::from).collect();
    lignes.sort();
    (lignes, String::from_utf8_lossy(&sortie.stderr).into_owned(), sortie.status.success())
}

#[test]
fn texte_et_dictionnaire_latin1() {
    // « caché » s'écrit cach\xe9 en latin-1 ; « cachè » est un autre mot, absent des deux dictionnaires.
    for (dictionnaire, secret) in [(&b"rendez\nvous\n"[..], &b"eraqrm ibhf pnpu\xe9\n"[..]), (b"cach\xe9\r\n", b"pnpu\xe9\n")] {
        let (lignes, erreurs, succes) = scanne("latin1", dictionnaire, ".".as_ref(), |d| {
            fs::write(d.join("a.txt"), secret).unwrap();
            fs::write(d.join("b.txt"), b"pnpu\xe8\n").unwrap();
        });
        assert_eq!(lignes, ["./a.txt peut contenir un cryptage ROT-13."], "{erreurs}");
        assert!(succes);
    }
}

#[test]
fn tabulation_verticale_separe_les_mots() {
    // split() de Python la prend pour un blanc ; Word s'en sert pour ses retours à la ligne forcés.
    let (lignes, ..) = scanne("blancs", DICTIONNAIRE, ".".as_ref(), |d| fs::write(d.join("a.txt"), b"eraqrm\x0bibhf").unwrap());
    assert_eq!(lignes, ["./a.txt peut contenir un cryptage ROT-13."]);
}

#[test]
fn lien_vers_un_dossier_non_suivi() {
    let (lignes, erreurs, succes) = scanne("boucle", DICTIONNAIRE, ".".as_ref(), |d| {
        fs::write(d.join("a.txt"), SECRET).unwrap();
        symlink(".", d.join("boucle.txt")).unwrap();
    });
    assert_eq!(lignes, ["./a.txt peut contenir un cryptage ROT-13."]);
    assert!(succes, "{erreurs}");
}

#[test]
fn nom_contenant_txt() {
    let noms = ["note.txt", "note.txt.1", "note.txt.bak", "note.txt~"];
    let (lignes, ..) = scanne("suffixes", DICTIONNAIRE, ".".as_ref(), |d| {
        for nom in noms.iter().chain(&["note.doc"]) {
            fs::write(d.join(nom), SECRET).unwrap();
        }
    });
    assert_eq!(lignes, noms.map(|nom| format!("./{nom} peut contenir un cryptage ROT-13.")));
}

#[test]
fn dossier_au_nom_latin1() {
    let nom = OsStr::from_bytes(b"dos_\xe9");
    let (lignes, erreurs, _) = scanne("nom_latin1", DICTIONNAIRE, nom, |d| {
        fs::create_dir(d.join(nom)).unwrap();
        fs::write(d.join(nom).join("a.txt"), SECRET).unwrap();
    });
    assert_eq!(lignes.len(), 1, "{erreurs}");
}

#[test]
fn ce_qui_n_a_pas_ete_lu_est_signale() {
    let (lignes, erreurs, succes) = scanne("illisible", DICTIONNAIRE, ".".as_ref(), |d| {
        fs::write(d.join("a.txt"), SECRET).unwrap();
        symlink("absent", d.join("casse.txt")).unwrap();
        // Un écrivain attend au bout du tube : un outil qui le lirait y trouverait le secret.
        let tube = d.join("tube.txt");
        assert!(Command::new("mkfifo").arg(&tube).status().unwrap().success());
        thread::spawn(move || fs::write(tube, SECRET));
    });
    assert_eq!(lignes, ["./a.txt peut contenir un cryptage ROT-13."]);
    assert!(erreurs.contains("casse.txt") && erreurs.contains("tube.txt") && !succes, "{erreurs}");

    let (_, erreurs, succes) = scanne("dossier_absent", DICTIONNAIRE, "absent".as_ref(), |_| ());
    assert!(erreurs.contains("absent") && !succes, "{erreurs}");
}
