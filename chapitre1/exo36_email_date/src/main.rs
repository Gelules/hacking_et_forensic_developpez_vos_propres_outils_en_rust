use std::io::Read;

fn main() {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let mail = mailparse::parse_mail(&input).unwrap();
    if let Some(date_hdr) = mail.headers.iter().find(|h| h.get_key().to_lowercase() == "date") {
        let date_str = date_hdr.get_value();
        // chrono refuse la date si le jour de semaine est faux, courant dans un message antidaté
        let date = date_str.trim_start_matches(|c: char| !c.is_ascii_digit());
        match chrono::DateTime::parse_from_rfc2822(date) {
            Ok(dt) => println!(
                "Le message a été envoyé le: {} (heure locale)",
                dt.with_timezone(&chrono::Local).format("%A %d %B %Y à %H:%M")
            ),
            Err(_) => {
                eprintln!("Format de date non reconnu: {date_str}");
                std::process::exit(1);
            }
        }
    } else {
        eprintln!("Pas de date trouvée");
        std::process::exit(1);
    }
}
