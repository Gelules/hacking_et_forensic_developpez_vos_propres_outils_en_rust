use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Output};
use std::{env, fs, process, thread};

/// Joint un fichier photo.png, créé dans un dossier propre au test, à un message destiné
/// à un faux serveur SMTP qui envoie d'avance toutes ses réponses.
/// Rend la sortie de l'outil et ce que le serveur a reçu.
fn send(test: &str, replies: &'static str) -> (Output, String) {
    let dir = env::temp_dir().join(format!("exo34_{test}_{}", process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("photo.png");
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
    fs::remove_dir_all(&dir).unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(addr).ok();
    (out, received.join().unwrap())
}

#[test]
fn names_the_file_without_its_directory() {
    let replies = "220 test\r\n250 ok\r\n250 ok\r\n250 ok\r\n354 go\r\n250 ok\r\n221 fin\r\n";
    let (out, received) = send("name", replies);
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
fn refused_recipient_is_a_failure() {
    let (out, _) = send("refused", "220 test\r\n250 ok\r\n250 ok\r\n550 inconnu\r\n221 fin\r\n");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("550"), "{out:?}");
}
