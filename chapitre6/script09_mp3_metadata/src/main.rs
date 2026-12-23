use id3::TagLike;
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let file = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script09_mp3_metadata <fichier.mp3>");
        std::process::exit(1);
    });
    let mut code = ExitCode::SUCCESS;
    let tag = id3::v1v2::read_from_path(&file).unwrap_or_else(|e| {
        eprintln!("Erreur de lecture des tags: {e}");
        let Some(partial) = e.partial_tag else {
            std::process::exit(1);
        };
        eprintln!("Lecture partielle : les tags placés après l'erreur manquent.");
        code = ExitCode::FAILURE;
        partial
    });
    // La crate id3 rend une étiquette vide, sans erreur, quand un en-tête étendu ID3v2.3 la décale.
    if tag.frames().next().is_none() {
        eprintln!("Étiquette ID3 vide ou illisible");
        code = ExitCode::FAILURE;
    }

    // La crate id3 met un octet nul entre plusieurs valeurs, et dans « AC/DC » en ID3v2.3.
    let show = |value: Option<&str>| {
        let value = value.unwrap_or("inconnu");
        value.trim_end_matches('\0').replace('\0', "/")
    };
    println!("Artiste: {}", show(tag.artist()));
    println!("Album: {}", show(tag.album()));
    println!("Titre: {}", show(tag.title()));
    if let Some(year) = tag.year().or_else(|| tag.date_recorded().map(|d| d.year)) {
        println!("Année: {year}");
    }
    code
}
