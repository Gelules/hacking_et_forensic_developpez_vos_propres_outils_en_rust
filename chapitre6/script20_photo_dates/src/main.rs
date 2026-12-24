use exif::{Error, In, Reader, Tag};
use std::env;
use std::fs::File;
use std::io::{self, BufReader, Write};
use std::path::Path;
use walkdir::WalkDir;

fn main() {
    let dossier = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script20_photo_dates <dossier>");
        std::process::exit(1);
    });
    let mut incomplet = false;
    // Ordre du livre : les fichiers d'un dossier, triés, puis ses sous-dossiers.
    for entry in WalkDir::new(dossier).sort_by_key(|e| (e.file_type().is_dir(), e.file_name().to_owned())) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => { eprintln!("{e}"); incomplet = true; continue; }
        };
        let path = entry.path();
        let nom = entry.file_name().to_string_lossy().to_uppercase();
        if path.is_dir() || !(nom.contains(".JPG") || nom.contains(".JPEG")) { continue; }
        match date(path, &mut incomplet) {
            Ok(date) => {
                io::stdout().write_all(&[path.as_os_str().as_encoded_bytes(), b"\n"].concat()).unwrap();
                println!("  {date}");
            }
            Err(e) => { eprintln!("{}: {e}", path.display()); incomplet = true; }
        }
    }
    if incomplet { std::process::exit(1); }
}

/// Date de numérisation, celle du livre, ou à défaut une autre : le nom du champ dit laquelle.
fn date(path: &Path, incomplet: &mut bool) -> Result<String, Error> {
    // Lire un tube nommé pourrait ne jamais finir.
    if !path.metadata()?.is_file() { return Err(io::Error::other("pas un fichier ordinaire").into()); }
    let lecture = Reader::new().continue_on_error(true).read_from_container(&mut BufReader::new(File::open(path)?));
    let exif = match lecture.or_else(|e| e.distill_partial_result(|erreurs| {
        for e in erreurs { eprintln!("{}: lecture EXIF partielle: {e}", path.display()); }
        *incomplet = true;
    })) {
        Err(Error::NotFound(_)) => return Ok("(pas de données EXIF)".into()),
        exif => exif?,
    };
    let champs = [Tag::DateTimeDigitized, Tag::DateTimeOriginal, Tag::DateTime];
    let champ = champs.into_iter().find_map(|tag| exif.get_field(tag, In::PRIMARY));
    Ok(champ.map_or("(pas de date)".into(), |c| format!("{}: {}", c.tag, c.display_value())))
}
