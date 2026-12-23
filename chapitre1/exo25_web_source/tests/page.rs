use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::{Command, Output};

/// Lance l'outil contre un serveur local qui envoie `head` et `body`, puis ferme.
fn fetch(head: String, body: Vec<u8>) -> Output {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        BufReader::new(&client).lines().find(|line| line.as_ref().unwrap().is_empty());
        write!(client, "HTTP/1.1 {head}\r\n\r\n").unwrap();
        client.write_all(&body).unwrap();
    });
    Command::new(env!("CARGO_BIN_EXE_exo25_web_source")).arg(url).env_clear().output().unwrap()
}

#[test]
fn restitue_les_octets_recus() {
    let body: Vec<u8> = (0..=255).cycle().take(5000).collect();
    let out = fetch("200 OK\r\nContent-Length: 5000".into(), body.clone());
    assert!(out.status.success());
    assert!(out.stdout == body, "{} octets reçus pour 5000 envoyés", out.stdout.len());
}

#[test]
fn signale_une_erreur_http() {
    let out = fetch("404 Not Found\r\nContent-Length: 13".into(), b"page d'erreur".to_vec());
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Status(404"));
}

#[test]
fn affiche_puis_signale_une_page_tronquee() {
    let out = fetch("200 OK\r\nContent-Length: 1000".into(), b"debut de la pag".to_vec());
    assert_eq!(out.stdout, b"debut de la pag");
    assert!(!out.status.success());
}
