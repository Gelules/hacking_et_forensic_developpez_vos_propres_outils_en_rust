use std::collections::HashSet;
use std::env;
use std::fs::File;
use std::io::{self, Read, Write};

fn main() {
    let path = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: exo03_zip_chase <fichier.zip> [index_depart]");
        std::process::exit(1);
    });
    let mut idx = env::args_os().nth(2).map_or("90052".into(), |i| i.to_string_lossy().into_owned());
    let mut archive = File::open(&path).map_err(Into::into).and_then(zip::ZipArchive::new).unwrap_or_else(|e| {
        eprintln!("{}: {e}", path.display());
        std::process::exit(1);
    });

    let mut lus = HashSet::new();
    let mut comments = String::new();
    let fin = loop {
        let name = format!("{idx}.txt");
        if !lus.insert(idx.clone()) { break Err(format!("{name}: déjà lu, la chaîne tourne en boucle")); }
        let mut data = Vec::new();
        let lecture = archive.by_name(&name).and_then(|mut entry| {
            entry.read_to_end(&mut data)?;
            // Bien des outils, dont `zip -c`, écrivent de l'UTF-8 sans l'indiquer : la crate le lit en CP437.
            comments.push_str(std::str::from_utf8(entry.comment_raw()).unwrap_or(entry.comment()));
            Ok(())
        });
        if let Err(e) = lecture { break Err(format!("{name}: {e}")); }
        print!("File {idx}:\t");
        io::stdout().write_all(&data).unwrap();
        println!();

        idx = data.iter().filter(|b| b.is_ascii_digit()).map(|&b| b as char).collect();
        if idx.is_empty() { break Ok(()); }
    };
    // Même quand la chaîne est coupée, les commentaires déjà réunis peuvent suffire.
    println!("{comments}");
    if let Err(e) = fin {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
