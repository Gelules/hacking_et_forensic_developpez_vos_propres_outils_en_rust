use std::io::Write;
use std::process::{Command, Output, Stdio};

/// Lance l'outil sur une machine réglée à UTC+1.
fn date_of(mail: &[u8]) -> Output {
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo36_email_date"))
        .env("TZ", "CET-1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    tool.stdin.take().unwrap().write_all(mail).unwrap();
    tool.wait_with_output().unwrap()
}

fn assert_date(mail: &[u8], expected: &str) {
    let out = date_of(mail);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains(expected), "{out:?}");
}

#[test]
fn date_is_shown_in_local_time() {
    assert_date(
        b"Date: Tue, 13 Dec 2011 22:02:05 +0100\n\n",
        "Tuesday 13 December 2011 à 22:02",
    );
    assert_date(
        b"Date: Tue, 13 Dec 2011 22:02:05 -0500\n\n",
        "Wednesday 14 December 2011 à 04:02",
    );
    assert_date(
        b"Date: Tue, 13 Dec 2011 22:02:05 UTC\n\n",
        "Tuesday 13 December 2011 à 23:02",
    );
}

#[test]
fn unreadable_body_does_not_hide_the_date() {
    assert_date(
        b"Date: Tue, 13 Dec 2011 22:02:05 +0100\nContent-Type: multipart/mixed; boundary=B\n\n--B\n D\xe9j\xe0\n",
        "Tuesday 13 December 2011 à 22:02",
    );
}

#[test]
fn wrong_weekday_and_trailing_space_are_ignored() {
    assert_date(
        b"Date: Sun, 13 Dec 2011 22:02:05 +0100 \n\n",
        "Tuesday 13 December 2011 à 22:02",
    );
}

#[test]
fn missing_date_is_a_failure() {
    for mail in [&b"Subject: x\n\n"[..], b" espace en tete\n"] {
        let out = date_of(mail);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
    }
}

#[test]
fn unknown_format_is_shown_and_fails() {
    let out = date_of(b"Date: Tue, 13 Dec 2011 22:02:05 CET\n\n");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(message.contains("Tue, 13 Dec 2011 22:02:05 CET"), "{out:?}");
}
