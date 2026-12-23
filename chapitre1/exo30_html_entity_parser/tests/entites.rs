use std::path::Path;
use std::process::Command;

#[test]
fn decode_les_entites_du_fichier_du_livre() {
    let page = "<HTML>\n<HEAD>\n<TITLE> Titre du Document &amp; Introduction</TITLE>\n</HEAD>\n<BODY>\nVoici le corps du texte\n</BODY>\n</HTML>\n";
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exo30_livre.html");
    std::fs::write(&path, page).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_exo30_html_entity_parser")).arg(&path).output().unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Titre (avec entités décodées):  Titre du Document & Introduction\n"
    );
}
