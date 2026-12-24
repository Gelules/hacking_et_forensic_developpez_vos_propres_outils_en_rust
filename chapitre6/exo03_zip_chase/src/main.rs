use std::env;
use std::fs::File;
use std::io::Read;

fn main() {
    let path = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: exo03_zip_chase <fichier.zip> [index_depart]");
        std::process::exit(1);
    });
    let mut idx = env::args().nth(2).unwrap_or_else(|| "90052".to_string());

    let file = File::open(&path).unwrap_or_else(|e| {
        eprintln!("{path}: {e}");
        std::process::exit(1);
    });
    let mut archive = zip::ZipArchive::new(file).unwrap_or_else(|e| {
        eprintln!("{path}: {e}");
        std::process::exit(1);
    });

    let mut history = Vec::new();

    loop {
        history.push(idx.clone());
        let name = format!("{idx}.txt");
        let mut data = String::new();
        archive
            .by_name(&name)
            .and_then(|mut entry| Ok(entry.read_to_string(&mut data)?))
            .unwrap_or_else(|e| {
                eprintln!("{name}: {e}");
                std::process::exit(1);
            });
        println!("File {idx}:\t{data}");

        let next: String = data.chars().filter(|c| c.is_ascii_digit()).collect();
        if next.len() <= 1 {
            break;
        }
        idx = next;
    }

    // Rassembler les commentaires de chaque fichier visité.
    let mut comments = String::new();
    for i in &history {
        let name = format!("{i}.txt");
        if let Ok(entry) = archive.by_name(&name) {
            comments.push_str(entry.comment());
        }
    }
    println!("{comments}");
}
