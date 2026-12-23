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

fn send(server: &str, to: &[&str]) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_exo37_smtp_debug"))
        .args([server, "a@b.fr"])
        .args(to)
        .output()
        .unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(server).ok();
    out
}

#[test]
fn shows_the_whole_dialogue() {
    let (addr, received) = server();
    let out = send(&addr, &["c@d.fr", "e@f.fr"]);
    assert!(out.status.success(), "{out:?}");
    let received = received.join().unwrap();
    for line in [
        "MAIL FROM:<a@b.fr>",
        "RCPT TO:<c@d.fr>",
        "RCPT TO:<e@f.fr>",
        "DATA",
        "Content-Type: text/plain; charset=utf-8",
        "QUIT",
    ] {
        assert!(received.iter().any(|l| l == line), "{line} absent de {received:#?}");
    }
    let dialogue = String::from_utf8(out.stderr).unwrap();
    for line in received.iter().map(String::as_str).chain(["220 test", "250 ok", "354 go"]) {
        assert!(dialogue.contains(line), "{line} absent de {dialogue}");
    }
}

#[test]
fn shows_the_refused_step() {
    let (addr, _received) = server();
    let out = send(&addr, &["refuse@d.fr"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let dialogue = String::from_utf8(out.stderr).unwrap();
    let step = dialogue.find("RCPT TO:<refuse@d.fr>").expect(&dialogue);
    assert!(dialogue[step..].contains("550 inconnu"), "{dialogue}");
}
