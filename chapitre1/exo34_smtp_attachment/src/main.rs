use lettre::{Message, SmtpTransport, Transport};
use lettre::message::{MultiPart, SinglePart, Attachment, header::ContentType};
use std::path::Path;
use std::{env, fs};

fn main() {
    // un nom de fichier peut ne pas être en UTF-8, ce que env::args() refuse
    let args: Vec<String> = env::args().take(4).collect();
    let Some(file) = env::args_os().nth(4) else {
        eprintln!("Usage: {} <serveur_smtp[:port]> <from> <to> <fichier>", args[0]);
        eprintln!("Adresses complètes : root@localhost, pas root.");
        std::process::exit(1);
    };
    let path = Path::new(&file);
    let filebody = fs::read(path).unwrap();
    let filename = path.file_name().unwrap().to_string_lossy().into_owned();
    // lettre encode la pièce jointe, ce que la RFC 2045 (6.4) interdit pour un type message/… (.eml, .mht)
    let mime = mime_guess::from_path(path).first_raw().filter(|m| !m.starts_with("message/"));
    let content_type = ContentType::parse(mime.unwrap_or("application/octet-stream")).unwrap();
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
    // une adresse IPv6 contient plusieurs « : » : pas de port
    let (host, port) = args[1].split_once(':').filter(|(_, port)| !port.contains(':')).unwrap_or((&args[1], "25"));
    let mailer = SmtpTransport::builder_dangerous(host).port(port.parse().expect("port invalide")).build();
    match mailer.send(&email) {
        Ok(_) => println!("Email avec pièce jointe envoyé"),
        Err(e) => {
            eprintln!("Erreur: {e}");
            std::process::exit(1);
        }
    }
}
