use std::path::Path;
use std::process::Command;

#[test]
fn liste_les_liens_d_un_fichier() {
    let page = "<a href=\"/a\">un</a> <a name=\"x\">ancre</a> <a href=\"b.html?c=1&amp;d=2\"><b>de</b>ux</a>";
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exo31b_liens.html");
    std::fs::write(&path, page).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_exo31b_html_links")).arg(&path).output().unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "Liens trouvés:\n  un -> /a\n  deux -> b.html?c=1&d=2\n");
}
