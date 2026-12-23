use std::env;
use std::fs::File;
use std::io::Read;

fn main() {
    let file = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script17_zip_reader <fichier.zip>");
        std::process::exit(1);
    });
    let f = match File::open(&file) { Ok(f) => f, Err(e) => { eprintln!("{file}: {e}"); std::process::exit(1); } };
    let mut archive = zip::ZipArchive::new(f).unwrap();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().to_string();
        let size = entry.size();
        println!("le fichier {name} contient {size} octets.");
        if size < 10000 {
            let mut content = String::new();
            entry.read_to_string(&mut content).unwrap_or(0);
            if !content.is_empty() {
                println!("Contenu: {content}");
            }
        }
    }
}
