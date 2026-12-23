use std::env;
use std::io::{self, Write};
use walkdir::WalkDir;

fn main() {
    let dir = env::args_os().nth(1).unwrap_or_else(|| ".".into());
    let args: Vec<String> = env::args_os().skip(2).map(|a| a.to_string_lossy().into_owned()).collect();
    let patterns = if args.is_empty() { "*.py;*.htm;*.html".into() } else { args.join(";") };
    let patterns: Vec<glob::Pattern> = patterns.split(';').map(|p| glob::Pattern::new(p).unwrap_or_else(|e| {
        eprintln!("Motif invalide {p}: {e}");
        std::process::exit(1);
    })).collect();
    let mut incomplet = false;
    // Ordre du livre : les fichiers d'un dossier, triés, puis ses sous-dossiers.
    for entry in WalkDir::new(dir).sort_by_key(|e| (e.file_type().is_dir(), e.file_name().to_owned())) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => { eprintln!("{e}"); incomplet = true; continue; }
        };
        let path = entry.path();
        if !path.is_dir() && patterns.iter().any(|p| p.matches(&entry.file_name().to_string_lossy())) {
            io::stdout().write_all(&[path.as_os_str().as_encoded_bytes(), b"\n"].concat()).unwrap();
        }
    }
    if incomplet { std::process::exit(1); }
}
