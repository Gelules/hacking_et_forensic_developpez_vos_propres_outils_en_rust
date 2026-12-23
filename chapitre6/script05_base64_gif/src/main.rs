use base64::Engine;
use std::{env, fs};

fn main() {
    let file = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script05_base64_gif <fichier_gif>");
        std::process::exit(1);
    });
    let data = fs::read(&file).unwrap_or_else(|e| {
        eprintln!("{}: {e}", file.display());
        std::process::exit(1);
    });
    if !data.starts_with(b"GIF8") {
        eprintln!("{} is not a GIF file", file.display());
        std::process::exit(1);
    }
    println!("{}", base64::engine::general_purpose::STANDARD.encode(&data));
}
