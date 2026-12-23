#![cfg(unix)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Tool(Child);

impl Drop for Tool {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[track_caller]
fn expect(stream: &mut impl Read, expected: &[u8]) {
    let mut received = vec![0; expected.len()];
    stream.read_exact(&mut received).expect("rien reçu à temps");
    assert_eq!(received.escape_ascii().to_string(), expected.escape_ascii().to_string());
}

fn start() -> (Tool, UnixStream, TcpStream) {
    let timeout = Some(Duration::from_secs(3));
    let (mut screen, stdout) = UnixStream::pair().unwrap();
    screen.set_read_timeout(timeout).unwrap();
    let tool = Tool(
        Command::new(env!("CARGO_BIN_EXE_exo09_chat_server"))
            .stdin(Stdio::piped())
            .stdout(OwnedFd::from(stdout))
            .spawn()
            .unwrap(),
    );
    expect(&mut screen, b"Chat serveur sur le port 5555...\n");
    let mut client = TcpStream::connect("127.0.0.1:5555").unwrap();
    client.set_read_timeout(timeout).unwrap();
    expect(&mut screen, format!("Connexion de {}\n", client.local_addr().unwrap()).as_bytes());
    expect(&mut client, b"Bonjour Editions ENI\n entrez un mot ou fin si vous voulez arreter la discussion ");
    (tool, screen, client)
}

#[track_caller]
fn exit_code(mut tool: Tool, mut screen: UnixStream) -> Option<i32> {
    // wait() ferme l'entrée de l'outil, ce qui l'arrêterait : sa sortie doit s'être fermée avant.
    assert_eq!(screen.read(&mut [0]).expect("la discussion continue"), 0);
    tool.0.wait().unwrap().code()
}

// Un seul test : deux outils ne peuvent pas se partager le port 5555.
#[test]
fn discute_jusqu_au_mot_fin_ou_au_depart_d_un_des_deux() {
    let (mut tool, mut screen, mut client) = start();
    tool.0.stdin.as_mut().unwrap().write_all(b"caf\xe9\n").unwrap();
    expect(&mut client, b"caf\xe9\n");

    let long = [b'\xe9'; 1100];
    client.write_all(&long).unwrap();
    expect(&mut screen, &[b"Client: ", &long[..]].concat());
    client.write_all(b" sans fin\n").unwrap();
    expect(&mut screen, b" sans fin\n");
    client.write_all(b"fin sans retour").unwrap();
    expect(&mut screen, b"Client: fin sans retour");
    client.write_all(b"au revoir\nfin\n").unwrap();
    expect(&mut screen, b"Client: au revoir\nfin\n");
    assert_eq!(exit_code(tool, screen), Some(0));

    let (tool, screen, client) = start();
    drop(client);
    assert_eq!(exit_code(tool, screen), Some(0));

    let (mut tool, screen, _client) = start();
    drop(tool.0.stdin.take());
    assert_eq!(exit_code(tool, screen), Some(0));

    // Fermer sans avoir tout lu coupe la connexion par un RST.
    let (mut tool, screen, client) = start();
    tool.0.stdin.as_mut().unwrap().write_all(b"non lu").unwrap();
    client.peek(&mut [0]).unwrap();
    drop(client);
    assert_eq!(exit_code(tool, screen), Some(101));
}
