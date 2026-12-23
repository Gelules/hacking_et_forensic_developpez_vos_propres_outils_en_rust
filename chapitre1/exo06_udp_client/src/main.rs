use std::net::UdpSocket;

fn main() {
    let socket = UdpSocket::bind("0.0.0.0:0").expect("Impossible de créer le socket");
    socket.send_to(b"Hello UDP", "127.0.0.1:9999").expect("Envoi impossible");
    println!("Message UDP envoyé");
}
