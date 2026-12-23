use std::io::{Read, Write};
use std::net::TcpStream;

fn main() {
    let mut stream = TcpStream::connect("www.google.com:80").expect("Connexion impossible");
    stream.write_all(b"GET / HTTP/1.0\r\nHost: www.google.com\r\n\r\n").unwrap();
    let mut buf = [0u8; 4096];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => print!("{}", String::from_utf8_lossy(&buf[..n])),
            Err(e) => { eprintln!("Erreur: {e}"); break; }
        }
    }
}
