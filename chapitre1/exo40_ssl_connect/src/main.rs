use native_tls::TlsConnector;
use std::io::{Read, Write};
use std::net::TcpStream;

fn main() {
    let host = std::env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    let connector = TlsConnector::new().unwrap();
    let stream = TcpStream::connect(format!("{host}:443")).unwrap();
    let mut tls = connector.connect(&host, stream).unwrap();
    println!("Connexion SSL établie");
    write!(tls, "GET / HTTP/1.0\r\nHost: {host}\r\n\r\n").unwrap();
    let mut response = String::new();
    tls.read_to_string(&mut response).unwrap();
    println!("{response}");
}
