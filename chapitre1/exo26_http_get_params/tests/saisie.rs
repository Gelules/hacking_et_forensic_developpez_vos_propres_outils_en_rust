use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(input: &str) -> Output {
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo26_http_get_params"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    tool.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    tool.wait_with_output().unwrap()
}

#[test]
fn construit_les_url_du_livre() {
    for (data, query) in [
        ("Python", "p=Python"),
        ("la chevre de monsieur seguin", "p=la+chevre+de+monsieur+seguin"),
        ("µm % $", "p=%C2%B5m+%25+%24"),
    ] {
        let out = run(&format!("google.fr\np\n{data}\n"));
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(stdout.ends_with(&format!("on utilise l'URL google.fr?{query}\n")), "{stdout}");
        assert!(out.status.success());
    }
}

#[test]
fn refuse_une_saisie_incomplete() {
    let out = run("google.fr\np\n");
    assert!(!out.status.success());
    assert!(String::from_utf8(out.stderr).unwrap().contains("saisie interrompue"));
    assert!(!String::from_utf8(out.stdout).unwrap().contains("on utilise"));
}
