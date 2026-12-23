use std::net::TcpStream;

fn main() {
    let stream = TcpStream::connect("www.google.com:80").expect("Connexion impossible");
    println!("Connecté à {:?}", stream.peer_addr().unwrap());
}
