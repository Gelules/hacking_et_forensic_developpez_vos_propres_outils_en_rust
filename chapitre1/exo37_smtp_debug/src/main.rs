use lettre::{Message, SmtpTransport, Transport};
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <serveur> <from> <to>", args[0]);
        std::process::exit(1);
    }
    let email = Message::builder()
        .from(args[2].parse().unwrap())
        .to(args[3].parse().unwrap())
        .subject("Test de message")
        .body("Voici un message envoyé depuis Rust.".to_string())
        .unwrap();
    let mailer = SmtpTransport::builder_dangerous(&args[1]).build();
    match mailer.send(&email) {
        Ok(resp) => println!("Envoyé avec succès: {:?}", resp),
        Err(e) => eprintln!("Erreur d'envoi: {e}"),
    }
}
