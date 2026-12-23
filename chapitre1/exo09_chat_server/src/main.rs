use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpListener;

fn main() {
    let listener = TcpListener::bind("0.0.0.0:5555").expect("Impossible de démarrer le serveur");
    println!("Chat serveur sur le port 5555...");
    let (stream, addr) = listener.accept().expect("Erreur accept");
    println!("Connexion de {addr}");
    let mut writer = stream.try_clone().unwrap();
    let reader = BufReader::new(stream);
    let stdin = io::stdin();
    std::thread::spawn(move || {
        for line in reader.lines() {
            match line {
                Ok(msg) => println!("Client: {msg}"),
                Err(_) => break,
            }
        }
    });
    for line in stdin.lock().lines() {
        let msg = line.unwrap();
        writeln!(writer, "{msg}").unwrap();
    }
}
