use lettre::{Message, SmtpTransport, Transport};
use lettre::message::{MultiPart, SinglePart, Attachment};
use lettre::message::header::{ContentType, HeaderName, HeaderValue};
use std::io::{self, BufRead, Write};
use std::path::Path;

fn read_line(prompt: &str) -> String {
    print!("{prompt}");
    io::stdout().flush().unwrap();
    let mut line = Vec::new();
    io::stdin().lock().read_until(b'\n', &mut line).unwrap();
    // une réponse qui n'est pas en UTF-8 est lue en Latin-1
    let line = String::from_utf8(line).unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect());
    line.trim().to_string()
}

fn read_page() -> SinglePart {
    let page = std::fs::read(read_line("Chemin de la page HTML: ")).expect("page HTML illisible");
    io::stdout().write_all(&page).unwrap();
    println!();
    match String::from_utf8(page) {
        Ok(text) => SinglePart::html(text),
        // sans charset, c'est la balise <meta> de la page qui l'annonce
        Err(e) => SinglePart::builder()
            .header(ContentType::parse("text/html").unwrap())
            .body(e.into_bytes()),
    }
}

fn main() {
    println!("=== Mailer ===");
    println!("1. Mail simple");
    println!("2. Mail HTML");
    println!("3. Mail HTML + pièce jointe");
    println!("Le mode 4 du livre, « mail bombing », n'est pas porté : il inonde une boîte aux lettres.");
    let choice = read_line("Choix: ");
    if !["1", "2", "3"].contains(&choice.as_str()) {
        eprintln!("Choix invalide");
        std::process::exit(1);
    }
    let server = read_line("Serveur SMTP[:port]: ");
    let from = read_line("De (adresse complète): ");
    let to = read_line("À (adresse complète): ");
    let subject = read_line("Sujet: ");
    let date = read_line("Date, envoyée telle quelle (vide : maintenant): ");

    let mut email = Message::builder()
        .from(from.parse().expect("adresse « De » invalide"))
        .to(to.parse().expect("adresse « À » invalide"))
        .subject(subject);
    if !date.is_empty() {
        email = email.raw_header(HeaderValue::new(HeaderName::new_from_ascii_str("Date"), date));
    }
    let email = match choice.as_str() {
        "1" => {
            let body = read_line("Message: ");
            email.message_id(None).header(ContentType::TEXT_PLAIN).body(body)
        }
        "2" => email.singlepart(read_page()),
        _ => {
            let page = read_page();
            let file = read_line("Fichier à joindre: ");
            let data = std::fs::read(&file).expect("fichier à joindre illisible");
            let name = Path::new(&file).file_name().unwrap().to_string_lossy().into_owned();
            let ct = ContentType::parse("application/octet-stream").unwrap();
            let attachment = Attachment::new(name).body(data, ct);
            email.multipart(MultiPart::mixed().singlepart(page).singlepart(attachment))
        }
    }
    .unwrap();

    // une adresse IPv6 contient plusieurs « : » : pas de port
    let (host, port) = server.split_once(':').filter(|(_, port)| !port.contains(':')).unwrap_or((&server, "25"));
    let mailer = SmtpTransport::builder_dangerous(host).port(port.parse().expect("port invalide")).build();
    match mailer.send(&email) {
        Ok(_) => println!("Email envoyé!"),
        Err(e) => {
            eprintln!("Erreur: {e}");
            std::process::exit(1);
        }
    }
}
