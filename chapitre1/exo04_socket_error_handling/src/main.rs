use std::env;
use std::io::{self, Write};
use std::net::TcpStream;

fn fetch(host: &str, port: &str, file: &str) -> Result<(), String> {
    let mut stream = TcpStream::connect(format!("{host}:{port}"))
        .map_err(|e| format!("Connexion impossible à {host}:{port}: {e}"))?;
    stream
        .write_all(format!("GET {file} HTTP/1.0\r\nHost: {host}\r\n\r\n").as_bytes())
        .map_err(|e| format!("Erreur d'envoi des données: {e}"))?;
    io::copy(&mut stream, &mut io::stdout())
        .and_then(|_| io::stdout().flush())
        .map_err(|e| format!("Réception interrompue, réponse incomplète: {e}"))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <host> <port> <fichier>", args[0]);
        std::process::exit(1);
    }
    if let Err(e) = fetch(&args[1], &args[2], &args[3]) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
