use std::io::{Read, Write};
use std::net::TcpListener;

fn main() {
    let listener = TcpListener::bind("0.0.0.0:5555").expect("Impossible de démarrer le serveur");
    println!("En attente de connexion sur le port 5555...");
    let (mut stream, addr) = listener.accept().expect("Erreur accept");
    println!("Connexion de {addr}");
    stream.write_all(b"Bienvenue!\n").unwrap();
    let mut buf = [0u8; 1024];
    let n = stream.read(&mut buf).unwrap();
    println!("Reçu: {}", String::from_utf8_lossy(&buf[..n]));
}
