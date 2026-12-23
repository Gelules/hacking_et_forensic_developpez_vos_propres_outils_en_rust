use lettre::{Message, SmtpTransport, Transport};
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <serveur_smtp> <from> <to>", args[0]);
        std::process::exit(1);
    }
    let email = Message::builder()
        .from(args[2].parse().unwrap())
        .to(args[3].parse().unwrap())
        .subject("Test")
        .body("Bonjour depuis Rust!".to_string())
        .unwrap();
    let mailer = SmtpTransport::builder_dangerous(&args[1]).build();
    match mailer.send(&email) {
        Ok(_) => println!("Email envoyé avec succès"),
        Err(e) => eprintln!("Erreur d'envoi: {e}"),
    }
}
