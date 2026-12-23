use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
use scraper::{Html, Selector};
use std::error::Error;

/// Jeu de caractères nommé dans un en-tête Content-Type ou une balise meta.
fn charset(text: &[u8]) -> Option<&'static Encoding> {
    let text = String::from_utf8_lossy(text).to_lowercase();
    let label = text.split_once("charset=")?.1.trim_start_matches(['"', '\'']);
    Encoding::for_label(label.split(['"', '\'', ';', ' ', '>']).next()?.as_bytes())
}

/// Lit un fichier local, ou une page si `source` est une URL.
fn read_page(source: &str) -> Result<String, Box<dyn Error>> {
    let mut encoding = None;
    let data = if source.contains("://") {
        // Par défaut, reqwest::blocking abandonne après 30 s
        let client = reqwest::blocking::Client::builder().timeout(None).build()?;
        let resp = client.get(source).send()?.error_for_status()?;
        encoding = resp.headers().get("content-type").and_then(|value| charset(value.as_bytes()));
        resp.bytes()?.into()
    } else {
        std::fs::read(source)?
    };
    // Une balise meta lisible octet par octet ne peut pas être en UTF-16, même si elle l'annonce
    let declared = || charset(&data[..data.len().min(1024)]).map(Encoding::output_encoding);
    let (text, _, malformed) = encoding.or_else(declared).unwrap_or(UTF_8).decode(&data);
    // Aucun accent valide : la page est en windows-1252 (latin-1) sans l'annoncer
    let latin1 = malformed && text.chars().all(|c| c.is_ascii() || c == char::REPLACEMENT_CHARACTER);
    Ok(if latin1 { WINDOWS_1252.decode(&data).0 } else { text }.into_owned())
}

fn main() -> Result<(), Box<dyn Error>> {
    let source = std::env::args().nth(1).unwrap_or_else(|| "http://www.google.com".into());
    let doc = Html::parse_document(&read_page(&source)?);
    let sel = Selector::parse("a[href]").unwrap();
    println!("Liens trouvés:");
    for el in doc.select(&sel) {
        if let Some(href) = el.value().attr("href") {
            println!("  {} -> {}", el.text().collect::<String>(), href);
        }
    }
    Ok(())
}
