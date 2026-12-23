use lettre::message::header::ContentType;
use lettre::{Message, SmtpTransport, Transport};
use std::env;
use tracing_subscriber::filter::LevelFilter;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <serveur[:port]> <from> <to> [to...]", args[0]);
        eprintln!("Adresses complètes : root@localhost, pas root.");
        std::process::exit(1);
    }
    // lettre y journalise tout ce qu'il envoie et reçoit
    tracing_subscriber::fmt()
        .with_max_level(LevelFilter::DEBUG)
        .with_writer(std::io::stderr)
        .init();
    let mut email = Message::builder().from(args[2].parse().expect("adresse <from> invalide"));
    for to in &args[3..] {
        email = email.to(to.parse().expect("adresse <to> invalide"));
    }
    let email = email
        .subject("Test de message")
        .header(ContentType::TEXT_PLAIN)
        .body("Voici un message envoyé depuis Rust.".to_string())
        .unwrap();
    let (host, port) = match args[1].split_once(':') {
        Some((host, port)) if !port.contains(':') => (host, port.parse().expect("port invalide")),
        _ => (args[1].as_str(), 25),
    };
    let mailer = SmtpTransport::builder_dangerous(host).port(port).build();
    match mailer.send(&email) {
        Ok(_) => println!("Envoyé avec succès à {} destinataire(s)", args.len() - 3),
        Err(e) => {
            eprintln!("Erreur d'envoi: {e}");
            std::process::exit(1);
        }
    }
}
