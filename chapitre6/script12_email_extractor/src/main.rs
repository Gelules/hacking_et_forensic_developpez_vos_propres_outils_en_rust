use regex::Regex;
use std::collections::HashSet;
use std::{env, fs};

fn main() {
    let files: Vec<String> = env::args().skip(1).collect();
    if files.is_empty() {
        eprintln!("Usage: script12_email_extractor <fichier1> [fichier2] ...");
        std::process::exit(1);
    }
    let re = Regex::new(r"[\w\-\.]+@[\w\-\.]+\.[a-zA-Z]{1,4}").unwrap();
    let mut found = HashSet::new();
    for file in &files {
        let content = fs::read_to_string(file).unwrap_or_default();
        for m in re.find_iter(&content) {
            found.insert(m.as_str().to_string());
        }
    }
    for email in &found {
        println!("{email}");
    }
}
