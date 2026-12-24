use std::collections::HashMap;
use std::env;
use std::fs;

fn main() {
    let path = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: exo02_ocr_rare_letters <fichier>");
        std::process::exit(1);
    });
    let content = fs::read_to_string(&path).unwrap_or_else(|e| {
        eprintln!("{path}: {e}");
        std::process::exit(1);
    });

    let mut counts: HashMap<char, usize> = HashMap::new();
    for ch in content.chars() {
        *counts.entry(ch).or_default() += 1;
    }

    let rare: String = content.chars().filter(|c| counts[c] == 1).collect();
    println!("{rare}");
}
