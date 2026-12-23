use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};

fn receive(client: &mut TcpStream) -> io::Result<()> {
    let mut buf = [0u8; 1024];
    loop {
        let n = client.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        let mut out = io::stdout().lock();
        out.write_all(b"Client: ")?;
        out.write_all(&buf[..n])?;
        out.flush()?;
        // Une lecture peut contenir plusieurs lignes, avec ou sans « \n » final.
        if buf[..n].split(|&b| b == b'\n').any(|line| line.trim_ascii() == b"fin") {
            return Ok(());
        }
    }
}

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
        let result = receive(&mut stream);
        if let Err(e) = &result {
            eprintln!("Réception interrompue: {e}");
        }
        std::process::exit(result.is_err().into());
    });
    io::copy(&mut io::stdin(), &mut writer).expect("Envoi impossible");
}
