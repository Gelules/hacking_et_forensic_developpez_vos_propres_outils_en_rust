use id3::{Tag, TagLike};
use std::env;

fn main() {
    let file = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script09_mp3_metadata <fichier.mp3>");
        std::process::exit(1);
    });
    match Tag::read_from_path(&file) {
        Ok(tag) => {
            println!("Artiste: {}", tag.artist().unwrap_or("inconnu"));
            println!("Album: {}", tag.album().unwrap_or("inconnu"));
            println!("Titre: {}", tag.title().unwrap_or("inconnu"));
            if let Some(year) = tag.year() {
                println!("Année: {year}");
            }
        }
        Err(e) => eprintln!("Erreur de lecture des tags: {e}"),
    }
}
