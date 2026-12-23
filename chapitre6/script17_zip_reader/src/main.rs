use std::env;
use std::fs::File;
use std::io::{self, Read, Write};

fn main() {
    let file = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script17_zip_reader <fichier.zip>");
        std::process::exit(1);
    });
    let mut archive = File::open(&file).map_err(Into::into).and_then(zip::ZipArchive::new).unwrap_or_else(|e| {
        eprintln!("{}: {e}", file.display());
        std::process::exit(1);
    });
    // La crate ne garde que la dernière des entrées de même nom.
    let mut incomplet = archive.has_duplicate_names();
    if incomplet { eprintln!("{}: noms en double, seule la dernière entrée de chaque nom est lue", file.display()); }
    for i in 0..archive.len() {
        let name = archive.name_for_index(i).unwrap().unwrap().into_owned();
        let mut content = Vec::new();
        if let Err(e) = archive.by_index(i).and_then(|mut entry| Ok(entry.read_to_end(&mut content)?)) {
            eprintln!("{name}: {e}"); incomplet = true; continue;
        }
        println!("le fichier {name} contient {} octets.", content.len());
        if !content.is_empty() {
            // Sans concat(), qui doublerait la mémoire prise par une grosse entrée.
            print!("Contenu: ");
            io::stdout().write_all(&content).unwrap();
            println!();
        }
    }
    if incomplet { std::process::exit(1); }
}
