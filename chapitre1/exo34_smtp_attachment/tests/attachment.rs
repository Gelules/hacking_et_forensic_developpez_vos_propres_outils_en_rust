#![cfg(unix)]
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};
use std::{fs, thread};

const OK: &str = "220 test\r\n250 ok\r\n250 ok\r\n250 ok\r\n354 go\r\n250 ok\r\n221 fin\r\n";

/// Joint un fichier à un message destiné à un faux serveur SMTP qui envoie d'avance toutes
/// ses réponses. Rend la sortie de l'outil et ce que le serveur a reçu.
fn send(name: &[u8], replies: &'static str) -> (Output, String) {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(name));
    fs::write(&file, b"\x89PNG\r\n\x1a\n").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        client.write_all(replies.as_bytes()).unwrap();
        let mut received = String::new();
        client.read_to_string(&mut received).ok();
        received
    });
    let out = Command::new(env!("CARGO_BIN_EXE_exo34_smtp_attachment"))
        .args([&addr, "a@b.fr", "c@d.fr"])
        .arg(&file)
        .output()
        .unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(addr).ok();
    (out, received.join().unwrap())
}

#[test]
fn names_the_file_without_its_directory() {
    let (out, received) = send(b"photo.png", OK);
    assert!(out.status.success(), "{out:?}");
    for line in [
        "\r\nContent-Disposition: attachment; filename=\"photo.png\"\r\n",
        "\r\nContent-Type: image/png\r\n",
        "\r\n\r\niVBORw0KGgo=\r\n",
    ] {
        assert!(received.contains(line), "{line} absent de {received}");
    }
}

#[test]
fn mail_is_attached_as_a_plain_file() {
    let (out, received) = send(b"courriel.eml", OK);
    assert!(out.status.success(), "{out:?}");
    assert!(received.contains("\r\nContent-Type: application/octet-stream\r\n"), "{received}");
}

#[test]
fn file_name_may_not_be_utf8() {
    let (out, received) = send(b"re\xe7u.png", OK);
    assert!(out.status.success(), "{out:?}");
    assert!(received.contains("\r\n\r\niVBORw0KGgo=\r\n"), "{received}");
}

#[test]
fn refused_recipient_is_a_failure() {
    let (out, _) = send(b"refus.txt", "220 test\r\n250 ok\r\n250 ok\r\n550 inconnu\r\n221 fin\r\n");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("550"), "{out:?}");
}
