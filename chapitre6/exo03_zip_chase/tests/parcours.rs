#![cfg(unix)]
use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;
use std::process::{Command, Output};
use zip::{write::FullFileOptions, ZipWriter};

/// Arrêté au bout de 10 s, avec le code 124 : une chaîne en boucle ne doit pas être suivie sans fin.
fn suit(archive: &Path, depart: &[&str]) -> Output {
    Command::new("timeout").arg("10").arg(env!("CARGO_BIN_EXE_exo03_zip_chase")).arg(archive).args(depart).output().unwrap()
}

/// Archive faite de ces fichiers (nom, texte), commentés chacun par son nom entre crochets.
fn archive(fichiers: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (nom, texte) in fichiers {
        zip.start_file(*nom, FullFileOptions::default().with_file_comment(format!("[{nom}]"))).unwrap();
        zip.write_all(texte).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Suit cette archive depuis « 10 ».
fn suit_archive(nom: &str, archive: &[u8]) -> (String, String, Option<i32>) {
    let chemin = Path::new(env!("CARGO_TARGET_TMPDIR")).join(nom);
    fs::write(&chemin, archive).unwrap();
    let sortie = suit(&chemin, &["10"]);
    fs::remove_file(chemin).unwrap();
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
    let (affiche, erreurs, code) = suit_archive("boucle.zip", &archive(&[("10.txt", b"suite : 20"), ("20.txt", b"suite : 10")]));
    assert_eq!(affiche, r"File 10:\tsuite : 20\nFile 20:\tsuite : 10\n[10.txt][20.txt]\n");
    assert!(erreurs.starts_with("10.txt: "), "{erreurs}");
    assert_eq!(code, Some(1));
}

#[test]
fn suite_absente_nommee_apres_les_commentaires_reunis() {
    let (affiche, erreurs, code) = suit_archive("absente.zip", &archive(&[("10.txt", b"suite : 20")]));
    assert_eq!(affiche, r"File 10:\tsuite : 20\n[10.txt]\n");
    assert!(erreurs.starts_with("20.txt: "), "{erreurs}");
    assert_eq!(code, Some(1));
}

#[test]
fn texte_non_utf8_rendu_tel_quel() {
    // « é » en latin-1.
    let (affiche, erreurs, code) = suit_archive("latin1.zip", &archive(&[("10.txt", b"termin\xe9")]));
    assert_eq!((affiche.as_str(), erreurs.as_str(), code), (r"File 10:\ttermin\xe9\n[10.txt]\n", "", Some(0)));
}

#[test]
fn numero_a_un_seul_chiffre_suivi() {
    let (affiche, erreurs, code) = suit_archive("chiffre.zip", &archive(&[("10.txt", b"suite : 5"), ("5.txt", b"fini")]));
    assert_eq!((affiche.as_str(), erreurs.as_str(), code), (r"File 10:\tsuite : 5\nFile 5:\tfini\n[10.txt][5.txt]\n", "", Some(0)));
}

#[test]
fn commentaire_en_utf8_qui_ne_se_dit_pas_utf8() {
    // Comme avec `zip -c`, puis en CP437. Ces textes occupent autant d'octets que « [10.txt] ».
    for (brut, lu) in [("[é.txt]".as_bytes(), r"[\xc3\xa9.txt]"), (b"[\x820.txt]", r"[\xc3\xa90.txt]")] {
        let mut zip = archive(&[("10.txt", b"fini")]);
        let place = zip.windows(8).position(|o| o == b"[10.txt]").unwrap();
        zip[place..][..8].copy_from_slice(brut);
        let (affiche, erreurs, code) = suit_archive("utf8.zip", &zip);
        assert_eq!((affiche, erreurs.as_str(), code), (format!(r"File 10:\tfini\n{lu}\n"), "", Some(0)));
    }
}

#[test]
fn commentaire_range_dans_le_champ_unicode() {
    // Champ 0x6375 : version, CRC-32 du commentaire ordinaire, puis le vrai texte, ici « é ».
    for (ordinaire, crc, lu) in [
        (b"[10.txt]", b"O\x97\xc7\xf9", r"\xc3\xa9"),
        // « 图片图片 » en GBK forme par hasard de l'UTF-8.
        (b"\xcd\xbc\xc6\xac\xcd\xbc\xc6\xac", b"\xc1\x89\x91\x1b", r"\xc3\xa9"),
        // `zip -c` garde le champ d'un commentaire qu'il remplace : le CRC ne va plus.
        (b"[\xc3\xa9.txt]", b"O\x97\xc7\xf9", r"[\xc3\xa9.txt]"),
    ] {
        let mut options = FullFileOptions::default().with_file_comment("[10.txt]");
        options.add_extra_field(0x6375, [b"\x01", &crc[..], b"\xc3\xa9"].concat(), true).unwrap();
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("10.txt", options).unwrap();
        let mut zip = zip.finish().unwrap().into_inner();
        let place = zip.windows(8).position(|o| o == b"[10.txt]").unwrap();
        zip[place..][..8].copy_from_slice(ordinaire);
        let (affiche, erreurs, code) = suit_archive("champ.zip", &zip);
        assert_eq!((affiche, erreurs.as_str(), code), (format!(r"File 10:\t\n{lu}\n"), "", Some(0)));
    }
}

#[test]
fn archive_absente_nommee() {
    let sortie = suit(Path::new("/absent.zip"), &[]);
    assert!(sortie.stderr.starts_with(b"/absent.zip: "));
    assert_eq!(sortie.status.code(), Some(1));
}
