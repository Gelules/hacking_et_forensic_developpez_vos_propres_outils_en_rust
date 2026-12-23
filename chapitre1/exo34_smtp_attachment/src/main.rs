use lettre::{Message, SmtpTransport, Transport};
use lettre::message::{MultiPart, SinglePart, Attachment, header::ContentType};
use std::{env, fs};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("Usage: {} <serveur_smtp> <from> <to> <fichier>", args[0]);
        std::process::exit(1);
    }
    let filebody = fs::read(&args[4]).unwrap();
    let content_type = ContentType::parse("application/octet-stream").unwrap();
    let attachment = Attachment::new(args[4].clone()).body(filebody, content_type);
    let email = Message::builder()
        .from(args[2].parse().unwrap())
        .to(args[3].parse().unwrap())
        .subject("Email avec pièce jointe")
        .multipart(
            MultiPart::mixed()
                .singlepart(SinglePart::plain("Bonjour, ci-joint le fichier.".to_string()))
                .singlepart(attachment),
        )
        .unwrap();
    let mailer = SmtpTransport::builder_dangerous(&args[1]).build();
    match mailer.send(&email) {
        Ok(_) => println!("Email avec pièce jointe envoyé"),
        Err(e) => eprintln!("Erreur: {e}"),
    }
}
