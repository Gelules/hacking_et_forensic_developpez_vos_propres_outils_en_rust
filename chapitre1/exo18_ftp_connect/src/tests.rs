use super::run;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Serveur d'une seule session : la bannière, puis une réponse par commande. Rend les commandes reçues.
fn serve(banner: &'static [u8], replies: &'static [&'static str]) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let server = thread::spawn(move || {
        let mut client = BufReader::new(listener.accept().unwrap().0);
        client.get_mut().write_all(banner).unwrap();
        let mut commands = Vec::new();
        for reply in replies {
            let mut command = String::new();
            client.read_line(&mut command).unwrap();
            commands.push(command);
            client.get_mut().write_all(reply.as_bytes()).unwrap();
        }
        commands
    });
    (address, server)
}

#[test]
fn shows_the_banner_and_logs_in_like_ftplib() {
    let (address, server) = serve(
        b"220-Bienvenue\r\n220 serveur pr\xeat\r\n",
        &["331 mot de passe\r\n", "230 connecte\r\n", "257 \"/pub\"\r\n", "221 au revoir\r\n"],
    );
    let mut out = Vec::new();
    run(&address, &mut out).unwrap();
    assert_eq!(
        server.join().unwrap(),
        ["USER anonymous\r\n", "PASS anonymous@\r\n", "PWD\r\n", "QUIT\r\n"]
    );
    let out = String::from_utf8(out).unwrap();
    assert!(out.starts_with("Bonjour: 220-Bienvenue\n220 serveur pr\u{fffd}t\n"), "{out}");
    assert!(out.ends_with("Répertoire courant: /pub\n"), "{out}");
}

#[test]
fn banner_cut_in_the_middle_is_an_error() {
    let (address, _server) = serve(b"220-Bienvenue\r\n", &[]);
    let (done, result) = mpsc::channel();
    thread::spawn(move || done.send(run(&address, &mut Vec::new()).is_err()));
    assert_eq!(result.recv_timeout(Duration::from_secs(5)), Ok(true));
}
