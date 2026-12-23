use std::io::{Read, Write};
use std::net::TcpStream;

fn main() {
    let mut stream = TcpStream::connect("www.google.com:80").expect("Connexion impossible");
    stream.write_all(b"GET / HTTP/1.0\r\nHost: www.google.com\r\n\r\n").unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    println!("{response}");
}
