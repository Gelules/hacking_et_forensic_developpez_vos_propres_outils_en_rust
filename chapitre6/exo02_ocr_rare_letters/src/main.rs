use std::collections::HashMap;
use std::env;
use std::fs;

fn main() {
    let path = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: exo02_ocr_rare_letters <fichier>");
        std::process::exit(1);
    });
    let octets = fs::read(&path).unwrap_or_else(|e| {
        eprintln!("{}: {e}", path.display());
        std::process::exit(1);
    });
    // Un texte qui n'est pas en UTF-8 est lu en latin-1, où chaque octet est un caractère.
    let content = String::from_utf8(octets).unwrap_or_else(|e| e.as_bytes().iter().map(|&b| b as char).collect());

    let mut counts: HashMap<char, usize> = HashMap::new();
    for ch in content.chars() {
        *counts.entry(ch).or_default() += 1;
    }

    let rare: String = content.chars().filter(|c| counts[c] == 1).collect();
    println!("{rare}");
}
