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
    // une adresse IPv6 contient plusieurs « : » : pas de port
    let (host, port) = args[1].split_once(':').filter(|(_, port)| !port.contains(':')).unwrap_or((&args[1], "25"));
    let mailer = SmtpTransport::builder_dangerous(host).port(port.parse().expect("port invalide")).build();
    match mailer.send(&email) {
        Ok(_) => println!("Envoyé avec succès à {} destinataire(s)", args.len() - 3),
        Err(e) => {
            eprintln!("Erreur d'envoi: {e}");
            std::process::exit(1);
        }
    }
}
