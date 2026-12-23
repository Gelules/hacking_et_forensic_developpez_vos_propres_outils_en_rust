use lettre::{Message, SmtpTransport, Transport};
use lettre::message::{MultiPart, SinglePart, Attachment, header::ContentType};
use std::path::Path;
use std::{env, fs};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("Usage: {} <serveur_smtp[:port]> <from> <to> <fichier>", args[0]);
        eprintln!("Adresses complètes : root@localhost, pas root.");
        std::process::exit(1);
    }
    let path = Path::new(&args[4]);
    let filebody = fs::read(path).unwrap();
    let filename = path.file_name().unwrap().to_string_lossy().into_owned();
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let content_type = ContentType::parse(mime.as_ref()).unwrap();
    let attachment = Attachment::new(filename).body(filebody, content_type);
    let email = Message::builder()
        .from(args[2].parse().expect("adresse <from> invalide"))
        .to(args[3].parse().expect("adresse <to> invalide"))
        .subject("Email avec pièce jointe")
        .multipart(
            MultiPart::mixed()
                .singlepart(SinglePart::plain("Bonjour, ci-joint le fichier.".to_string()))
                .singlepart(attachment),
        )
        .unwrap();
    let (host, port) = match args[1].split_once(':') {
        Some((host, port)) if !port.contains(':') => (host, port.parse().expect("port invalide")),
        _ => (args[1].as_str(), 25),
    };
    let mailer = SmtpTransport::builder_dangerous(host).port(port).build();
    match mailer.send(&email) {
        Ok(_) => println!("Email avec pièce jointe envoyé"),
        Err(e) => {
            eprintln!("Erreur: {e}");
            std::process::exit(1);
        }
    }
}
