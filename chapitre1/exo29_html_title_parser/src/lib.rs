use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
use scraper::{Html, Selector};
use std::error::Error;
use std::ffi::OsStr;

/// Jeu de caractères nommé dans un en-tête Content-Type ou la balise meta qui en tient lieu.
fn charset(text: &[u8]) -> Option<&'static Encoding> {
    let text = String::from_utf8_lossy(text).to_lowercase();
    let label = text.split_once("charset=")?.1.trim_start_matches(['"', '\'']);
    Encoding::for_label(label.split(['"', '\'', ';', ' ']).next()?.as_bytes())
}

/// Lit un fichier local, ou une page si `source` est une URL.
pub fn read_page(source: &OsStr) -> Result<String, Box<dyn Error>> {
    let mut header = None;
    let data = if let Some(url) = source.to_str().filter(|source| source.contains("://")) {
        let mut resp = reqwest::blocking::get(url)?.error_for_status()?;
        header = resp.headers().get("content-type").and_then(|value| charset(value.as_bytes()));
        // copy_to() attend chaque bloc 30 s au plus ; bytes() n'accorderait que 30 s à la page entière
        let mut data = Vec::new();
        resp.copy_to(&mut data)?;
        data
    } else {
        std::fs::read(source)?
    };
    // Rien ne la décompresse ici : elle passerait pour une page sans titre
    if data.starts_with(b"\x1f\x8b") {
        return Err("page compressée (gzip)".into());
    }
    // La norme HTML veut la balise meta charset dans les 1024 premiers octets
    let head = Html::parse_document(&String::from_utf8_lossy(&data[..data.len().min(1024)]));
    let meta = head.select(&Selector::parse("meta").unwrap()).find_map(|tag| match tag.attr("charset") {
        Some(label) => Encoding::for_label(label.as_bytes()),
        None => charset(tag.attr("content")?.as_bytes()),
    });
    // De l'UTF-8 valide en est, quoi que dise la balise ; mais une page tout en ASCII peut être en ISO-2022-JP
    let utf8 = (!data.is_ascii() && std::str::from_utf8(&data).is_ok()).then_some(UTF_8);
    // Une balise lisible octet par octet ne peut pas être en UTF-16, même si elle l'annonce
    let (text, used, malformed) = header.or(utf8).or(meta.map(Encoding::output_encoding)).unwrap_or(UTF_8).decode(&data);
    let wrong = text.matches(char::REPLACEMENT_CHARACTER).count();
    let valid = text.chars().filter(|c| !c.is_ascii()).count() - wrong;
    if !malformed || wrong <= valid {
        return Ok(text.into_owned());
    }
    // Page windows-1252 (latin-1) non annoncée : ses rares caractères valides sont fortuits, comme « É» »
    let real = |c| matches!(c, '\u{80}'..='\u{ff}' | 'Œ' | 'œ' | '\u{2000}'..='\u{2fff}' | '\u{10000}'..);
    if !text.contains(real) {
        return Ok(WINDOWS_1252.decode(&data).0.into_owned());
    }
    // Annoncée dans un autre jeu, comme l'EUC-JP, elle y est sans doute : seul un bloc venu d'ailleurs est faux
    if used != UTF_8 {
        return Ok(text.into_owned());
    }
    // « é », « œ », « ’ » ou un emoji sont sans doute vrais : la page mêle les deux, et chaque octet faux est du latin-1
    Ok(data.utf8_chunks().flat_map(|part| [part.valid().into(), WINDOWS_1252.decode(part.invalid()).0]).collect())
}
