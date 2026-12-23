use lettre::{Message, SmtpTransport, Transport};
use lettre::message::{MultiPart, SinglePart, Attachment, header::ContentType};
use std::io::{self, Write};

fn read_line(prompt: &str) -> String {
    print!("{prompt}");
    io::stdout().flush().unwrap();
    let mut s = String::new();
    io::stdin().read_line(&mut s).unwrap();
    s.trim().to_string()
}

fn main() {
    println!("=== Mailer ===");
    println!("1. Mail simple");
    println!("2. Mail HTML");
    println!("3. Mail HTML + pièce jointe");
    let choice = read_line("Choix: ");
    let server = read_line("Serveur SMTP: ");
    let from = read_line("De: ");
    let to = read_line("À: ");
    let subject = read_line("Sujet: ");

    let email = match choice.as_str() {
        "1" => {
            let body = read_line("Message: ");
            Message::builder().from(from.parse().unwrap()).to(to.parse().unwrap())
                .subject(subject).body(body).unwrap()
        }
        "2" => {
            let body = read_line("Corps HTML: ");
            Message::builder().from(from.parse().unwrap()).to(to.parse().unwrap())
                .subject(subject)
                .header(ContentType::TEXT_HTML)
                .body(body).unwrap()
        }
        "3" => {
            let body = read_line("Corps HTML: ");
            let file = read_line("Fichier à joindre: ");
            let data = std::fs::read(&file).unwrap();
            let ct = ContentType::parse("application/octet-stream").unwrap();
            let attachment = Attachment::new(file).body(data, ct);
            Message::builder().from(from.parse().unwrap()).to(to.parse().unwrap())
                .subject(subject)
                .multipart(MultiPart::mixed()
                    .singlepart(SinglePart::html(body))
                    .singlepart(attachment))
                .unwrap()
        }
        _ => { eprintln!("Choix invalide"); return; }
    };

    let mailer = SmtpTransport::builder_dangerous(&server).build();
    match mailer.send(&email) {
        Ok(_) => println!("Email envoyé!"),
        Err(e) => eprintln!("Erreur: {e}"),
    }
}
