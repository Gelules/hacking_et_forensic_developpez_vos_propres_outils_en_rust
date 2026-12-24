use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Output, Stdio};
use std::thread;

/// Lance l'outil contre un faux serveur SMTP qui envoie d'avance toutes ses réponses.
/// Rend la sortie de l'outil et ce que le serveur a reçu.
fn send(replies: &'static str, to: &str, message: &[u8]) -> (Output, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        client.write_all(replies.as_bytes()).unwrap();
        let mut received = String::new();
        client.read_to_string(&mut received).ok();
        received
    });
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo32_smtp_send"))
        .args([&addr, "a@b.fr", to])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    tool.stdin.take().unwrap().write_all(message).ok();
    let out = tool.wait_with_output().unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(addr).ok();
    (out, received.join().unwrap())
}

#[test]
fn sends_stdin_to_each_recipient() {
    let replies = "220 test\r\n250 ok\r\n250 ok\r\n250 ok\r\n250 ok\r\n354 go\r\n250 ok\r\n221 fin\r\n";
    let (out, received) = send(replies, "c@d.fr\u{a0}, e@f.fr", "Votre reçu est joint.\n.\nfin\n".as_bytes());
    assert!(out.status.success(), "{out:?}");
    for line in [
        "RCPT TO:<c@d.fr>\r\nRCPT TO:<e@f.fr>\r\n",
        "\r\nContent-Type: text/plain; charset=utf-8\r\n",
        "\r\n\r\nVotre re=C3=A7u est joint.\r\n..\r\nfin\r\n",
    ] {
        assert!(received.contains(line), "{line} absent de {received}");
    }
    assert!(!received.contains("Subject:"), "{received}");
}

#[test]
fn keeps_the_bytes_of_a_latin1_message() {
    let replies = "220 test\r\n250 ok\r\n250 ok\r\n250 ok\r\n354 go\r\n250 ok\r\n221 fin\r\n";
    let (out, received) = send(replies, "c@d.fr", b"D\xe9j\xe0\n");
    assert!(out.status.success(), "{out:?}");
    assert!(received.contains("charset=unknown-8bit"), "{received}");
    assert!(received.contains("\r\n\r\nROlq4Ao="), "{received}");
}

#[test]
fn refused_recipient_is_a_failure() {
    let (out, _) = send("220 test\r\n250 ok\r\n250 ok\r\n550 inconnu\r\n221 fin\r\n", "c@d.fr", b"x\n");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("550"), "{out:?}");
}
