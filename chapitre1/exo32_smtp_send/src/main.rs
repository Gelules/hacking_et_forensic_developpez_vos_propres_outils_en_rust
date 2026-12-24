use lettre::message::header::ContentType;
use lettre::{Message, SmtpTransport, Transport};
use std::env;
use std::io::Read;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <serveur_smtp[:port]> <from> <to[,to...]>", args[0]);
        eprintln!("Le message est lu sur l'entrée standard. Adresses complètes : root@localhost, pas root.");
        std::process::exit(1);
    }
    let mut email = Message::builder().from(args[2].parse().expect("adresse <from> invalide"));
    for to in args[3].split(',') {
        email = email.to(to.trim().parse().expect("adresse <to> invalide"));
    }
    println!("Entrez le message :");
    let mut body = Vec::new();
    std::io::stdin().read_to_end(&mut body).unwrap();
    let email = match String::from_utf8(body) {
        Ok(text) => email.header(ContentType::TEXT_PLAIN).body(text),
        // charset inconnu (RFC 1428) : les octets partent tels quels, comme dans le livre
        Err(e) => email
            .header(ContentType::parse("text/plain; charset=unknown-8bit").unwrap())
            .body(e.into_bytes()),
    }
    .unwrap();
    // une adresse IPv6 contient plusieurs « : » : pas de port
    let (host, port) = args[1].split_once(':').filter(|(_, port)| !port.contains(':')).unwrap_or((&args[1], "25"));
    let mailer = SmtpTransport::builder_dangerous(host).port(port.parse().expect("port invalide")).build();
    match mailer.send(&email) {
        Ok(_) => println!("Email envoyé avec succès"),
        Err(e) => {
            eprintln!("Erreur d'envoi: {e}");
            std::process::exit(1);
        }
    }
}
