use mailparse::MailHeaderMap;
use std::io::{Read, Write};

fn main() -> Result<(), mailparse::MailParseError> {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let (headers, start) = mailparse::parse_headers(&input)?;
    println!("*** Headers du message ***");
    // un fichier mbox commence par une ligne « From … », qui n'est pas un en-tête
    for header in headers.iter().skip_while(|h| h.get_key().starts_with("From ")) {
        println!("{}: {}", header.get_key(), header.get_value());
    }
    let ctype = mailparse::parse_content_type(&headers.get_first_value("Content-Type").unwrap_or_default());
    let boundary = ctype.params.get("boundary").filter(|_| ctype.mimetype.starts_with("multipart/"));
    // les parties ne sont pas analysées : mal formées ou trop imbriquées, elles feraient échouer mailparse
    if boundary.is_some_and(|b| String::from_utf8_lossy(&input[start - 1..]).contains(&format!("\n--{b}"))) {
        eprintln!("Ce programme ne supporte pas le multipart");
        std::process::exit(1);
    }
    println!("{}", "-".repeat(78));
    if let Some(subject) = headers.get_first_value("Subject") {
        println!("Sujet: {subject}");
    }
    println!("{}", "-".repeat(78));
    println!("Corps du message:");
    let mail = mailparse::parse_mail(&input)?;
    let body = mail.get_body_raw().and_then(|raw| match String::from_utf8(raw) {
        // us-ascii est aussi le charset par défaut : mailparse y lirait l'UTF-8 comme du cp1252
        Ok(text) if ctype.charset.eq_ignore_ascii_case("us-ascii") => Ok(text),
        _ => mail.get_body(),
    });
    match body {
        Ok(text) => println!("{text}"),
        Err(e) => {
            std::io::stdout().write_all(&input[start..]).unwrap();
            eprintln!("Corps affiché tel que reçu, faute de pouvoir le décoder : {e}");
            std::process::exit(1);
        }
    }
    Ok(())
}
