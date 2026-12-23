use mailparse::MailHeaderMap;
use std::io::Read;

fn main() -> Result<(), mailparse::MailParseError> {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let (headers, _) = mailparse::parse_headers(&input)?;
    let header = headers.get_first_value("Date").unwrap_or_default();
    // chrono ne connaît pas « UTC » et refuse un jour de semaine faux, courant dans un message antidaté
    let date = header.trim_end().trim_start_matches(|c: char| !c.is_ascii_digit()).replace("UTC", "GMT");
    match chrono::DateTime::parse_from_rfc2822(&date) {
        Ok(dt) => println!(
            "Le message a été envoyé le: {} (heure locale)",
            dt.with_timezone(&chrono::Local).format("%A %d %B %Y à %H:%M")
        ),
        Err(_) => {
            eprintln!("Pas de date valide trouvée: {header}");
            std::process::exit(1);
        }
    }
    Ok(())
}
