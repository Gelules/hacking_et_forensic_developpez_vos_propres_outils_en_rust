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
fn utf8_body_is_kept_when_its_charset_is_missing_or_wrong() {
    for charset in ["", "; charset=ANSI_X3.4-1968", "; charset=iso-8859-1", "; charset=inconnu"] {
        let (_, stdout, _) = analyze(format!("Content-Type: text/plain{charset}\n\nDéjà\n").as_bytes());
        assert!(stdout.contains("\nDéjà\n"), "{charset}: {stdout}");
    }
}

#[test]
fn other_charsets_are_followed() {
    // ces deux corps sont aussi de l'UTF-8 valide
    let bodies = [("iso-2022-jp", &b"\x1b$B$3$s\x1b(B"[..], "こん"), ("gb2312", b"\xcd\xa8\xd6\xaa", "通知")];
    for (charset, body, text) in bodies {
        let headers = format!("Content-Type: text/plain; charset={charset}\n\n");
        let (_, stdout, _) = analyze(&[headers.as_bytes(), body].concat());
        assert!(stdout.contains(text), "{stdout}");
    }
}

#[test]
fn multipart_is_refused_without_reading_its_parts() {
    let unreadable = "Content-Type: multipart/mixed; boundary=B\n\npreambule\n--B\n sans en-tete\n--B--\n";
    let nested = |i| format!("Content-Type: multipart/mixed; boundary={i:05}\n\n--{i:05}\n");
    for mail in [unreadable.to_string(), (0..12000).map(nested).collect()] {
        let (code, stdout, stderr) = analyze(format!("Subject: x\n{mail}").as_bytes());
        assert_eq!(code, Some(1), "{stderr}");
        assert!(stdout.contains("Subject: x\n") && !stdout.contains("preambule"), "{stdout}");
        assert!(stderr.contains("multipart"), "{stderr}");
    }
}

#[test]
fn multipart_without_any_part_is_shown() {
    let (code, stdout, _) = analyze(b"Content-Type: multipart/mixed; boundary=B\n\npartie B absente\n");
    assert_eq!(code, Some(0));
    assert!(stdout.contains("\npartie B absente\n"), "{stdout}");
}

#[test]
fn unreadable_headers_are_an_error() {
    let (code, _, stderr) = analyze(b" espace en tete\nSubject: x\n\ntexte\n");
    assert_eq!(code, Some(1), "{stderr}");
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
