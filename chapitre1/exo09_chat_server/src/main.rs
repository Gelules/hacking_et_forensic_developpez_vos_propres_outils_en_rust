use std::io::{self, Read, Write};
use std::net::TcpListener;

fn main() {
    let listener = TcpListener::bind("0.0.0.0:5555").expect("Impossible de démarrer le serveur");
    println!("Chat serveur sur le port 5555...");
    let (mut stream, addr) = listener.accept().expect("Erreur accept");
    println!("Connexion de {addr}");
    let mut writer = stream.try_clone().unwrap();
    writer
        .write_all(b"Bonjour Editions ENI\n entrez un mot ou fin si vous voulez arreter la discussion ")
        .expect("Envoi impossible");
    std::thread::spawn(move || {
        io::copy(&mut io::stdin(), &mut writer).expect("Envoi impossible");
        std::process::exit(0);
    });
    let mut buf = [0u8; 1024];
    loop {
        let n = stream.read(&mut buf).expect("Réception interrompue");
        if n == 0 {
            break;
        }
        print!("Client: ");
        io::stdout().write_all(&buf[..n]).unwrap();
        io::stdout().flush().unwrap();
        // Une lecture peut contenir plusieurs lignes, avec ou sans « \n » final.
        if buf[..n].split(|&b| b == b'\n').any(|line| line.trim_ascii() == b"fin") {
            break;
        }
    }
}
