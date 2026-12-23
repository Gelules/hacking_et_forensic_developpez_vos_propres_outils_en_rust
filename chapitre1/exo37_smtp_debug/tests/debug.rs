use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::thread;

/// Lance l'outil contre un faux serveur SMTP qui envoie d'avance toutes ses réponses.
/// Rend le code de sortie, la sortie d'erreur et ce que le serveur a reçu.
fn send(replies: &'static str) -> (Option<i32>, String, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        client.write_all(replies.as_bytes()).unwrap();
        let mut received = String::new();
        client.read_to_string(&mut received).ok();
        received
    });
    let out = Command::new(env!("CARGO_BIN_EXE_exo37_smtp_debug"))
        .args([&addr, "a@b.fr", "c@d.fr", "e@f.fr"])
        .output()
        .unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(addr).ok();
    (out.status.code(), String::from_utf8(out.stderr).unwrap(), received.join().unwrap())
}

#[test]
fn shows_the_whole_dialogue() {
    let replies = "220 test\r\n250 ok\r\n250 ok\r\n250 ok\r\n250 ok\r\n354 go\r\n250 ok\r\n221 fin\r\n";
    let (code, dialogue, received) = send(replies);
    assert_eq!(code, Some(0), "{dialogue}");
    for line in [
        "MAIL FROM:<a@b.fr>\r\nRCPT TO:<c@d.fr>\r\nRCPT TO:<e@f.fr>\r\nDATA\r\n",
        "\r\nContent-Type: text/plain; charset=utf-8\r\n",
        "\r\n.\r\nQUIT\r\n",
    ] {
        assert!(received.contains(line), "{line} absent de {received}");
    }
    for line in replies.lines().chain(received.lines()) {
        assert!(dialogue.contains(line), "{line} absent de {dialogue}");
    }
}

#[test]
fn shows_the_refused_step() {
    let (code, dialogue, _) = send("220 test\r\n250 ok\r\n250 ok\r\n250 ok\r\n550 inconnu\r\n221 fin\r\n");
    assert_eq!(code, Some(1), "{dialogue}");
    let step = dialogue.find("RCPT TO:<e@f.fr>").expect(&dialogue);
    assert!(dialogue[step..].contains("550 inconnu"), "{dialogue}");
}
