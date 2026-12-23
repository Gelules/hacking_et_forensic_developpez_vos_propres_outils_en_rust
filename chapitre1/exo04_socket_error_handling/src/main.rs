use std::env;
use std::io::{self, Write};
use std::net::TcpStream;

fn fetch(host: &str, port: &str, file: &[u8]) -> Result<(), String> {
    let mut stream = TcpStream::connect(format!("{host}:{port}"))
        .map_err(|e| format!("Connexion impossible à {host}:{port}: {e}"))?;
    stream
        .write_all(&[b"GET ", file, b" HTTP/1.0\r\nHost: ", host.as_bytes(), b"\r\n\r\n"].concat())
        .map_err(|e| format!("Erreur d'envoi des données: {e}"))?;
    io::copy(&mut stream, &mut io::stdout())
        .and_then(|_| io::stdout().flush())
        .map_err(|e| format!("Réception interrompue, réponse incomplète: {e}"))
}

fn main() {
    let args: Vec<_> = env::args_os().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <host> <port> <fichier>", args[0].display());
        std::process::exit(1);
    }
    let (host, port) = (args[1].to_string_lossy(), args[2].to_string_lossy());
    if let Err(e) = fetch(&host, &port, args[3].as_encoded_bytes()) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
