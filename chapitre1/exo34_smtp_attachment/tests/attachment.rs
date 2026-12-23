use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Output};
use std::thread::{self, JoinHandle};

/// Faux serveur SMTP : sert un client, refuse « refuse@… » et rend les lignes reçues.
fn server() -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let lines = BufReader::new(client.try_clone().unwrap()).lines();
        let (mut received, mut in_message) = (Vec::new(), false);
        client.write_all(b"220 test\r\n").unwrap();
        for line in lines.map_while(Result::ok) {
            let reply = match line.as_str() {
                "." if in_message => {
                    in_message = false;
                    "250 ok\r\n"
                }
                _ if in_message => "",
                "DATA" => {
                    in_message = true;
                    "354 go\r\n"
                }
                l if l.contains("<refuse@") => "550 inconnu\r\n",
                _ => "250 ok\r\n",
            };
            received.push(line);
            if client.write_all(reply.as_bytes()).is_err() {
                break;
            }
        }
        received
    });
    (addr, received)
}

/// Joint un fichier photo.png créé dans un dossier propre au test.
fn send(test: &str, server: &str, to: &str) -> Output {
    let dir = std::env::temp_dir().join(format!("exo34_{test}_{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("photo.png");
    fs::write(&file, b"\x89PNG\r\n\x1a\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_exo34_smtp_attachment"))
        .args([server, "a@b.fr", to])
        .arg(&file)
        .output()
        .unwrap();
    fs::remove_dir_all(&dir).unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(server).ok();
    out
}

#[test]
fn names_the_file_without_its_directory() {
    let (addr, received) = server();
    let out = send("name", &addr, "c@d.fr");
    assert!(out.status.success(), "{out:?}");
    let received = received.join().unwrap();
    for line in [
        "Content-Disposition: attachment; filename=\"photo.png\"",
        "Content-Type: image/png",
        "iVBORw0KGgo=",
    ] {
        assert!(received.iter().any(|l| l == line), "{line} absent de {received:#?}");
    }
}

#[test]
fn refused_recipient_is_a_failure() {
    let (addr, _received) = server();
    let out = send("refused", &addr, "refuse@d.fr");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("550"), "{out:?}");
}
