use std::io::{Read, Write};

fn main() {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    // un fichier mbox commence par une ligne « From … », qui n'est pas un en-tête
    let message = if input.starts_with(b"From ") {
        input.splitn(2, |&b| b == b'\n').nth(1).unwrap_or_default()
    } else {
        &input[..]
    };
    let mail = mailparse::parse_mail(message).unwrap();
    println!("*** Headers du message ***");
    for header in &mail.headers {
        println!("{}: {}", header.get_key(), header.get_value());
    }
    if !mail.subparts.is_empty() {
        eprintln!("Ce programme ne supporte pas le multipart");
        std::process::exit(1);
    }
    println!("{}", "-".repeat(78));
    if let Some(subject) = mail.headers.iter().find(|h| h.get_key().to_lowercase() == "subject") {
        println!("Sujet: {}", subject.get_value());
    }
    println!("{}", "-".repeat(78));
    println!("Corps du message:");
    let body = mail.get_body_raw().and_then(|raw| match String::from_utf8(raw) {
        // us-ascii est aussi le charset par défaut : mailparse y lirait l'UTF-8 comme du cp1252
        Ok(text) if mail.ctype.charset.eq_ignore_ascii_case("us-ascii") => Ok(text),
        _ => mail.get_body(),
    });
    match body {
        Ok(text) => println!("{text}"),
        Err(e) => {
            let raw = &mail.raw_bytes[mail.get_headers().get_raw_bytes().len()..];
            std::io::stdout().write_all(raw).unwrap();
            eprintln!("Corps affiché tel que reçu, faute de pouvoir le décoder : {e}");
            std::process::exit(1);
        }
    }
}
