use regex::bytes::Regex;
use std::collections::BTreeSet;
use std::{env, fs};

fn main() {
    let files: Vec<_> = env::args_os().skip(1).collect();
    if files.is_empty() {
        eprintln!("Usage: script12_email_extractor <fichier1> [fichier2] ...");
        std::process::exit(1);
    }
    // L'expression du livre, qui exige en plus deux caractères avant l'arobase et raterait a@b.fr.
    let re = Regex::new(r"[\w\-][\w\-\.]*@[\w\-][\w\-\.]+[a-zA-Z]{1,4}").unwrap();
    let mut found = BTreeSet::new();
    let mut incomplet = false;
    for file in &files {
        let content = fs::read(file).unwrap_or_else(|e| {
            eprintln!("{}: {e}", file.display()); incomplet = true; Vec::new()
        });
        for m in re.find_iter(&content) {
            found.insert(String::from_utf8_lossy(m.as_bytes()).into_owned());
        }
    }
    for email in &found {
        println!("{email}");
    }
    if incomplet { std::process::exit(1); }
}
