use std::io::Write;
use std::process::{Command, Stdio};

/// Rend le code de sortie, la sortie standard et la sortie d'erreur.
fn analyze(mail: &[u8]) -> (Option<i32>, String, String) {
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo35_email_analyzer"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    tool.stdin.take().unwrap().write_all(mail).unwrap();
    let out = tool.wait_with_output().unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn latin1_subject_and_body_are_decoded() {
    let mail = b"Subject: \xe9t\xe9\nContent-Type: text/plain; charset=iso-8859-1\n\nD\xe9j\xe0\n";
    let (code, stdout, stderr) = analyze(mail);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stdout.contains("Sujet: été\n"), "{stdout}");
    assert!(stdout.contains("Déjà\n"), "{stdout}");
}

#[test]
fn utf8_body_without_charset_is_kept() {
    let (_, stdout, _) = analyze("Subject: x\n\nDéjà\n".as_bytes());
    assert!(stdout.contains("Déjà\n"), "{stdout}");
}

#[test]
fn multipart_is_refused_after_its_headers() {
    let mail = b"Subject: x\nContent-Type: multipart/mixed; boundary=B\n\npreambule\n--B\n\ntexte\n--B--\n";
    let (code, stdout, stderr) = analyze(mail);
    assert_eq!(code, Some(1));
    assert!(stdout.contains("Subject: x\n"), "{stdout}");
    assert!(!stdout.contains("preambule"), "{stdout}");
    assert!(stderr.contains("multipart"), "{stderr}");
}

#[test]
fn undecodable_body_is_shown_as_received() {
    let mail = b"Subject: x\nContent-Transfer-Encoding: base64\n\nQm9uam91ciB0b3V0IGxlIG1vbmR\n";
    let (code, stdout, stderr) = analyze(mail);
    assert_eq!(code, Some(1));
    assert!(stdout.contains("Qm9uam91ciB0b3V0IGxlIG1vbmR\n"), "{stdout}");
    assert!(stderr.contains("Base64"), "{stderr}");
}

#[test]
fn mbox_separator_is_not_a_header() {
    let mail = b"From - Mon Mar 05 23:31:00 2012\nSubject: x\n\ntexte\n";
    let (code, stdout, _) = analyze(mail);
    assert_eq!(code, Some(0));
    assert!(!stdout.contains("From -"), "{stdout}");
    assert!(stdout.contains("Sujet: x\n") && stdout.contains("texte\n"), "{stdout}");
}
