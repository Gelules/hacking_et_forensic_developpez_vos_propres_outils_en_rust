// Dates des photos d'un dossier (p. 224-225, second chap6_script11.py)
// Parcourt un répertoire, ouvre chaque .jpg/.jpeg et affiche
// la date de numérisation (DateTimeDigitized).

use exif::{In, Reader, Tag};
use std::env;
use std::fs::File;
use std::io::BufReader;
use walkdir::WalkDir;

fn main() {
    let dossier = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script20_photo_dates <dossier>");
        std::process::exit(1);
    });

    for entry in WalkDir::new(&dossier).into_iter().filter_map(Result::ok) {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !ext.eq_ignore_ascii_case("jpg") && !ext.eq_ignore_ascii_case("jpeg") {
            continue;
        }
        let Ok(file) = File::open(path) else { continue };
        let Ok(exif) = Reader::new().read_from_container(&mut BufReader::new(file)) else {
            println!("{}", path.display());
            println!("  (pas de données EXIF)");
            continue;
        };
        println!("{}", path.display());
        if let Some(field) = exif.get_field(Tag::DateTimeDigitized, In::PRIMARY) {
            println!("  {}", field.display_value());
        } else if let Some(field) = exif.get_field(Tag::DateTimeOriginal, In::PRIMARY) {
            println!("  {}", field.display_value());
        } else if let Some(field) = exif.get_field(Tag::DateTime, In::PRIMARY) {
            println!("  {}", field.display_value());
        } else {
            println!("  (pas de date)");
        }
    }
}
