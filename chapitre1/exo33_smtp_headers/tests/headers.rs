use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Output};
use std::thread;

/// Lance l'outil contre un faux serveur SMTP qui envoie d'avance toutes ses réponses.
/// Rend la sortie de l'outil et ce que le serveur a reçu.
fn send(replies: &'static str) -> (Output, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        client.write_all(replies.as_bytes()).unwrap();
        let mut received = String::new();
        client.read_to_string(&mut received).ok();
        received
    });
    let out = Command::new(env!("CARGO_BIN_EXE_exo33_smtp_headers"))
        .args([&addr, "a@b.fr", "c@d.fr"])
        .args(["Mon sujet", "Thu, 27 Oct 2011 11:22:51 +0100", "Bonjour Bob"])
        .output()
        .unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(addr).ok();
    (out, received.join().unwrap())
}

#[test]
fn sends_the_headers_as_given() {
    let (out, received) =
        send("220 test\r\n250 ok\r\n250 ok\r\n250 ok\r\n354 go\r\n250 ok\r\n221 fin\r\n");
    assert!(out.status.success(), "{out:?}");
    for line in [
        "\r\nSubject: Mon sujet\r\n",
        "\r\nDate: Thu, 27 Oct 2011 11:22:51 +0100\r\n",
        "\r\nMessage-ID: <",
        "\r\nContent-Type: text/plain; charset=utf-8\r\n",
        "\r\n\r\nBonjour Bob\r\n",
    ] {
        assert!(received.contains(line), "{line} absent de {received}");
    }
}

#[test]
fn refused_recipient_is_a_failure() {
    let (out, _) = send("220 test\r\n250 ok\r\n250 ok\r\n550 inconnu\r\n221 fin\r\n");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("550"), "{out:?}");
}
