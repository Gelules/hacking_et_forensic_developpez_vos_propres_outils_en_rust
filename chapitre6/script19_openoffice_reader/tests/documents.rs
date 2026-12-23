#![cfg(unix)]
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};
use zip::{write::SimpleFileOptions, ZipWriter};

/// Lance l'outil avec ces arguments sur ces documents (nom, content.xml) ; un document vide n'a pas de content.xml.
fn lit(args: &[&str], documents: &[(&[u8], &str)]) -> Output {
    let chemins: Vec<OsString> = documents.iter().map(|(nom, xml)| {
        let chemin = Path::new(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(nom));
        let mut zip = ZipWriter::new(File::create(&chemin).unwrap());
        zip.start_file(if xml.is_empty() { "mimetype" } else { "content.xml" }, SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        zip.finish().unwrap();
        chemin.into()
    }).collect();
    let sortie = Command::new(env!("CARGO_BIN_EXE_script19_openoffice_reader")).args(args).args(&chemins).output().unwrap();
    for chemin in chemins { fs::remove_file(chemin).unwrap(); }
    sortie
}

fn lignes(octets: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(octets).lines().map(String::from).collect()
}

#[test]
fn chaque_document_est_nomme_et_lu() {
    for nom in [&b"deux.odt"[..], b"deux_\xe9.odt"] {
        let sortie = lit(&[], &[(b"un.odt", "<p>premier</p>"), (nom, "<p>second</p>")]);
        let lignes = lignes(&sortie.stdout);
        assert_eq!(lignes.len(), 4, "{lignes:?} {}", String::from_utf8_lossy(&sortie.stderr));
        assert!(lignes[0].contains("un.odt") && lignes[1] == "premier", "{lignes:?}");
        assert!(lignes[2].contains("deux") && lignes[3] == "second", "{lignes:?}");
    }
}

#[test]
fn texte_rendu_comme_dans_le_document() {
    let sortie = lit(&[], &[(b"entites.odt", "<p>l&apos;été  &amp;\n l&apos;hiver</p><p>«\u{a0}&lt;b&gt;\u{a0}» &quot;&amp;lt;&quot;</p>")]);
    assert_eq!(lignes(&sortie.stdout).last().unwrap(), "l'été & l'hiver «\u{a0}<b>\u{a0}» \"&lt;\"");
}

#[test]
fn xml_exact_de_chaque_document() {
    let sortie = lit(&["--xml"], &[(b"xml1.odt", "<p>l&apos;un</p>"), (b"xml2.odt", "<p>\n  l&apos;autre</p>")]);
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "<p>l&apos;un</p>\n<p>\n  l&apos;autre</p>\n");
}

#[test]
fn document_illisible_signale() {
    let sortie = lit(&["/absent.odt"], &[(b"sans_contenu.odt", ""), (b"sain.odt", "<p>sain</p>")]);
    let erreurs = String::from_utf8_lossy(&sortie.stderr);
    assert_eq!(lignes(&sortie.stdout).last().map(String::as_str), Some("sain"), "{erreurs}");
    assert!(erreurs.contains("/absent.odt") && erreurs.contains("sans_contenu.odt"), "{erreurs}");
    assert_eq!(sortie.status.code(), Some(1));
}
