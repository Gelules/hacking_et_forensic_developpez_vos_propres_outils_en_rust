use std::io::{self, Write};
use std::{env, fs};
use walkdir::WalkDir;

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
    for entry in WalkDir::new(dir) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => { eprintln!("{e}"); incomplet = true; continue; }
        };
        let path = entry.path();
        // Un fichier donné en argument est lu quel que soit son nom.
        if entry.depth() > 0 && !entry.file_name().to_string_lossy().contains(".txt") { continue; }
        // Un lien vers un dossier n'est ni suivi ni lu, comme avec os.walk.
        if path.is_dir() { continue; }
        let content = fs::metadata(path).and_then(|m| {
            // Lire un tube nommé ou un périphérique pourrait ne jamais finir.
            if m.is_file() { fs::read(path) } else { Err(io::Error::other("pas un fichier ordinaire")) }
        }).unwrap_or_else(|e| {
            eprintln!("{}: {e}", path.display()); incomplet = true; Vec::new()
        });
        let decoded: Vec<u8> = content.into_iter().map(rot13).collect();
        // split() de Python coupe aussi à la tabulation verticale, contrairement à is_ascii_whitespace.
        let words = decoded.split(|c| matches!(c, b' ' | b'\t'..=b'\r')).filter(|w| !w.is_empty());
        let score: i64 = words.map(|w| if dict.contains(&w) { 1 } else { -1 }).sum();
        if score > 0 {
            io::stdout().write_all(&[path.as_os_str().as_encoded_bytes(), b" peut contenir un cryptage ROT-13.\n"].concat()).unwrap();
        }
    }
    if incomplet { std::process::exit(1); }
}
