use std::io::Read;

fn main() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    let mail = mailparse::parse_mail(input.as_bytes()).unwrap();
    if let Some(date_hdr) = mail.headers.iter().find(|h| h.get_key().to_lowercase() == "date") {
        let date_str = date_hdr.get_value();
        match chrono::DateTime::parse_from_rfc2822(&date_str) {
            Ok(dt) => println!("Le message a été envoyé le: {}", dt.format("%A %d %B %Y à %H:%M")),
            Err(_) => println!("Format de date non reconnu: {date_str}"),
        }
    } else {
        println!("Pas de date trouvée");
    }
}
