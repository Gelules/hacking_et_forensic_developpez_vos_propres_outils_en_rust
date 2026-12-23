use base64::Engine;
use std::io::{self, Write};

fn main() {
    print!("Entrez le message en base 64: ");
    io::stdout().flush().unwrap();
    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    match base64::engine::general_purpose::STANDARD.decode(input.trim()) {
        Ok(decoded) => println!("Message original: {}", String::from_utf8_lossy(&decoded)),
        Err(e) => eprintln!("Erreur de décodage: {e}"),
    }
}
