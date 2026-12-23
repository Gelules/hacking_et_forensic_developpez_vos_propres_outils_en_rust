use std::{env, fs};

fn rot13(s: &str) -> String {
    s.chars().map(|c| match c {
        'a'..='m' | 'A'..='M' => (c as u8 + 13) as char,
        'n'..='z' | 'N'..='Z' => (c as u8 - 13) as char,
        _ => c,
    }).collect()
}

fn main() {
    let dir = env::args().nth(1).unwrap_or_else(|| ".".into());
    let dict_content = fs::read_to_string("dictionnaire").unwrap_or_else(|_| {
        eprintln!("Fichier 'dictionnaire' requis"); std::process::exit(1);
    });
    let dict: Vec<&str> = dict_content.lines().collect();
    for entry in walkdir(std::path::Path::new(&dir)) {
        if entry.extension().map_or(false, |e| e == "txt") {
            let content = fs::read_to_string(&entry).unwrap_or_default();
            let mut found = 0;
            let mut not_found = 0;
            for line in content.lines() {
                let decoded = rot13(line);
                for word in decoded.split_whitespace() {
                    if dict.contains(&word) { found += 1; } else { not_found += 1; }
                }
            }
            if found > not_found {
                println!("{} peut contenir un cryptage ROT-13.", entry.display());
            }
        }
    }
}

fn walkdir(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() { files.extend(walkdir(&path)); }
            else { files.push(path); }
        }
    }
    files
}
