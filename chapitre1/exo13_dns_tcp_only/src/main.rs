use std::net::{TcpStream, ToSocketAddrs};

fn main() {
    let host = std::env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    match (host.as_str(), 80u16).to_socket_addrs() {
        Ok(addrs) => {
            for addr in addrs {
                match TcpStream::connect(addr) {
                    Ok(_) => println!("TCP OK: {addr}"),
                    Err(e) => println!("TCP FAIL: {addr} ({e})"),
                }
            }
        }
        Err(e) => eprintln!("Erreur: {e}"),
    }
}
