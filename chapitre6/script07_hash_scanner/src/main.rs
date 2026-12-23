use md5::{Md5, Digest};
use std::io::{Write, BufRead, BufReader};
use std::net::TcpStream;
use std::{env, fs};

fn scan_dir(dir: &std::path::Path) {
    let entries = fs::read_dir(dir).unwrap();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir(&path);
        } else if let Ok(content) = fs::read(&path) {
            let hash = hex::encode(Md5::digest(&content));
            match TcpStream::connect("hash.cymru.com:43") {
                Ok(mut stream) => {
                    if write!(stream, "{hash}\r\n").is_err() { continue; }
                    let mut reader = BufReader::new(stream);
                    let mut response = String::new();
                    while reader.read_line(&mut response).unwrap_or(0) > 0 {}
                    if !response.contains("NO_DATA") {
                        println!("<INFECTED>:{}", path.display());
                    }
                }
                Err(_) => eprintln!("Connexion impossible à hash.cymru.com"),
            }
        }
    }
}

fn main() {
    let dir = env::args().nth(1).unwrap_or_else(|| ".".into());
    scan_dir(std::path::Path::new(&dir));
}
