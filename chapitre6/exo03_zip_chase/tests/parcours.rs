#![cfg(unix)]
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output};
use zip::{write::FullFileOptions, ZipWriter};

/// Arrêté au bout de 2 s, avec le code 124 : une chaîne en boucle ne doit pas être suivie sans fin.
fn suit(archive: &Path, depart: &[&str]) -> Output {
    Command::new("timeout").arg("2").arg(env!("CARGO_BIN_EXE_exo03_zip_chase")).arg(archive).args(depart).output().unwrap()
}

/// Suit depuis « 10 » une archive faite de ces fichiers (nom, texte), commentés chacun par son nom entre crochets.
fn suit_fichiers(nom: &str, fichiers: &[(&str, &[u8])]) -> (String, String, Option<i32>) {
    let archive = Path::new(env!("CARGO_TARGET_TMPDIR")).join(nom);
    let mut zip = ZipWriter::new(File::create(&archive).unwrap());
    for (nom, texte) in fichiers {
        zip.start_file(*nom, FullFileOptions::default().with_file_comment(format!("[{nom}]"))).unwrap();
        zip.write_all(texte).unwrap();
    }
    zip.finish().unwrap();
    let sortie = suit(&archive, &["10"]);
    fs::remove_file(archive).unwrap();
    (sortie.stdout.escape_ascii().to_string(), String::from_utf8(sortie.stderr).unwrap(), sortie.status.code())
}

#[test]
fn archive_du_livre() {
    let sortie = suit(&Path::new(env!("CARGO_MANIFEST_DIR")).join("channel.zip"), &[]);
    let affiche = String::from_utf8(sortie.stdout).unwrap();
    let (textes, commentaires) = affiche.split_once("Collect the comments.\n").unwrap();
    assert!(textes.starts_with("File 90052:\tNext nothing is 94191\nFile 94191:\t"));
    assert_eq!(textes.lines().count(), 909);
    assert_eq!(
        commentaires.trim_end(),
        "****************************************************************
****************************************************************
**                                                            **
**   OO    OO    XX      YYYY    GG    GG  EEEEEE NN      NN  **
**   OO    OO  XXXXXX   YYYYYY   GG   GG   EEEEEE  NN    NN   **
**   OO    OO XXX  XXX YYY   YY  GG GG     EE       NN  NN    **
**   OOOOOOOO XX    XX YY        GGG       EEEEE     NNNN     **
**   OOOOOOOO XX    XX YY        GGG       EEEEE      NN      **
**   OO    OO XXX  XXX YYY   YY  GG GG     EE         NN      **
**   OO    OO  XXXXXX   YYYYYY   GG   GG   EEEEEE     NN      **
**   OO    OO    XX      YYYY    GG    GG  EEEEEE     NN      **
**                                                            **
****************************************************************
 **************************************************************"
    );
    assert!(sortie.status.success());
}

#[test]
fn chaine_en_boucle_arretee() {
    let (affiche, erreurs, code) = suit_fichiers("boucle.zip", &[("10.txt", b"suite : 20"), ("20.txt", b"suite : 10")]);
    assert_eq!(affiche, r"File 10:\tsuite : 20\nFile 20:\tsuite : 10\n[10.txt][20.txt]\n");
    assert!(erreurs.starts_with("10.txt: "), "{erreurs}");
    assert_eq!(code, Some(1));
}

#[test]
fn suite_absente_nommee_apres_les_commentaires_reunis() {
    let (affiche, erreurs, code) = suit_fichiers("absente.zip", &[("10.txt", b"suite : 20")]);
    assert_eq!(affiche, r"File 10:\tsuite : 20\n[10.txt]\n");
    assert!(erreurs.starts_with("20.txt: "), "{erreurs}");
    assert_eq!(code, Some(1));
}

#[test]
fn texte_non_utf8_rendu_tel_quel() {
    // « é » en latin-1.
    let (affiche, erreurs, code) = suit_fichiers("latin1.zip", &[("10.txt", b"termin\xe9")]);
    assert_eq!((affiche.as_str(), erreurs.as_str(), code), (r"File 10:\ttermin\xe9\n[10.txt]\n", "", Some(0)));
}
