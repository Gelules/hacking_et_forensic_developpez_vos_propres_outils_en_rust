use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <host> <port> <fichier>", args[0]);
        std::process::exit(1);
    }
    let addr = format!("{}:{}", args[1], args[2]);
    let stream = TcpStream::connect(&addr);
    match stream {
        Ok(mut s) => {
            s.write_all(b"GET / HTTP/1.0\r\nHost: ").unwrap();
            s.write_all(args[1].as_bytes()).unwrap();
            s.write_all(b"\r\n\r\n").unwrap();
            let mut response = String::new();
            s.read_to_string(&mut response).unwrap();
            fs::write(&args[3], &response).unwrap();
            println!("Résultat sauvegardé dans {}", args[3]);
        }
        Err(e) => eprintln!("Connexion impossible à {addr}: {e}"),
    }
}
