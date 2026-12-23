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

fn send(server: &str, to: &str) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_exo33_smtp_headers"))
        .args([server, "a@b.fr", to])
        .args(["Mon sujet", "Thu, 27 Oct 2011 11:22:51 +0100", "Bonjour Bob"])
        .output()
        .unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(server).ok();
    out
}

#[test]
fn sends_the_headers_as_given() {
    let (addr, received) = server();
    let out = send(&addr, "c@d.fr");
    assert!(out.status.success(), "{out:?}");
    let received = received.join().unwrap();
    for line in [
        "Subject: Mon sujet",
        "Date: Thu, 27 Oct 2011 11:22:51 +0100",
        "Bonjour Bob",
    ] {
        assert!(received.iter().any(|l| l == line), "{line} absent de {received:#?}");
    }
    assert!(received.iter().any(|l| l.starts_with("Message-ID: <")), "{received:#?}");
}

#[test]
fn refused_recipient_is_a_failure() {
    let (addr, _received) = server();
    let out = send(&addr, "refuse@d.fr");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("550"), "{out:?}");
}
