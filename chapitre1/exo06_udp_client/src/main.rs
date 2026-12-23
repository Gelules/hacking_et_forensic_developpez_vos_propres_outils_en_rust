use std::env;
use std::io::{self, BufRead, Write};
use std::net::UdpSocket;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <host> <port>", args[0]);
        std::process::exit(1);
    }
    let socket = UdpSocket::bind("0.0.0.0:0").expect("Impossible de créer le socket");
    socket.connect(format!("{}:{}", args[1], args[2])).expect("Connexion impossible");
    println!("Entrez les données à transmettre");
    let mut line = Vec::new();
    io::stdin().lock().read_until(b'\n', &mut line).expect("Lecture impossible");
    socket.send(line.trim_ascii()).expect("Envoi impossible");
    println!("Attente de réponse, Ctrl-C pour arrêter");
    // Taille maximale d'un datagramme : avec les 2048 octets du livre, la fin d'un plus long serait perdue.
    let mut buf = [0u8; 65535];
    loop {
        let n = socket.recv(&mut buf).expect("Réception impossible");
        if n == 0 {
            break;
        }
        io::stdout().write_all(&buf[..n]).unwrap();
        println!();
    }
}
