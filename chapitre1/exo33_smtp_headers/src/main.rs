use lettre::message::header::{ContentType, HeaderName, HeaderValue};
use lettre::{Message, SmtpTransport, Transport};
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 7 {
        eprintln!("Usage: {} <serveur_smtp[:port]> <from> <to> <sujet> <date> <message>", args[0]);
        eprintln!("La date part telle quelle : \"Thu, 27 Oct 2011 11:22:51 +0100\".");
        eprintln!("Adresses complètes : root@localhost, pas root.");
        std::process::exit(1);
    }
    // .date() la convertirait en UTC
    let date = HeaderValue::new(HeaderName::new_from_ascii_str("Date"), args[5].clone());
    let email = Message::builder()
        .from(args[2].parse().expect("adresse <from> invalide"))
        .to(args[3].parse().expect("adresse <to> invalide"))
        .subject(&args[4])
        .raw_header(date)
        .message_id(None)
        .header(ContentType::TEXT_PLAIN)
        .body(args[6].clone())
        .unwrap();
    let (host, port) = match args[1].split_once(':') {
        Some((host, port)) if !port.contains(':') => (host, port.parse().expect("port invalide")),
        _ => (args[1].as_str(), 25),
    };
    let mailer = SmtpTransport::builder_dangerous(host).port(port).build();
    match mailer.send(&email) {
        Ok(_) => println!("Email envoyé"),
        Err(e) => {
            eprintln!("Erreur: {e}");
            std::process::exit(1);
        }
    }
}
