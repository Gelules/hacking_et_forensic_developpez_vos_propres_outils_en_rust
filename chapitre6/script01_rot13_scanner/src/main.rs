use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn rot13(c: u8) -> u8 {
    match c {
        b'a'..=b'm' | b'A'..=b'M' => c + 13,
        b'n'..=b'z' | b'N'..=b'Z' => c - 13,
        _ => c,
    }
}

fn main() {
    let dir = env::args_os().nth(1).unwrap_or_else(|| ".".into());
    let dict_content = fs::read("dictionnaire").unwrap_or_else(|e| {
        eprintln!("Fichier 'dictionnaire' requis: {e}"); std::process::exit(1);
    });
    let dict: Vec<&[u8]> = dict_content.split(|&c| c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).collect();
    let mut incomplet = false;
    for entry in walkdir(Path::new(&dir), &mut incomplet) {
        if entry.file_name().is_some_and(|n| n.to_string_lossy().contains(".txt")) {
            let content = fs::metadata(&entry).and_then(|m| {
                // Lire un tube nommé ou un périphérique pourrait ne jamais finir.
                if m.is_file() { fs::read(&entry) } else { Err(io::Error::other("pas un fichier ordinaire")) }
            }).unwrap_or_else(|e| {
                eprintln!("{}: {e}", entry.display()); incomplet = true; Vec::new()
            });
            let decoded: Vec<u8> = content.into_iter().map(rot13).collect();
            let mut found = 0;
            let mut not_found = 0;
            // split() de Python coupe aussi à la tabulation verticale, contrairement à is_ascii_whitespace.
            for word in decoded.split(|c| matches!(c, b' ' | b'\t'..=b'\r')).filter(|w| !w.is_empty()) {
                if dict.contains(&word) { found += 1; } else { not_found += 1; }
            }
            if found > not_found {
                println!("{} peut contenir un cryptage ROT-13.", entry.display());
            }
        }
    }
    if incomplet { std::process::exit(1); }
}

fn walkdir(dir: &Path, incomplet: &mut bool) -> Vec<PathBuf> {
    let mut files = Vec::new();
    match fs::read_dir(dir).and_then(|entries| entries.collect::<io::Result<Vec<_>>>()) {
        Ok(entries) => for entry in entries {
            let path = entry.path();
            // Un lien vers un dossier n'est ni suivi ni lu, comme avec os.walk.
            if !path.is_dir() { files.push(path); }
            else if !path.is_symlink() { files.extend(walkdir(&path, incomplet)); }
        },
        Err(e) => { eprintln!("{}: {e}", dir.display()); *incomplet = true; }
    }
    files
}
