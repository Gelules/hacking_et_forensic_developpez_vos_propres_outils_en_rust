use base64::Engine;
use std::{env, fs};

fn main() {
    let file = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script05_base64_gif <fichier_gif>");
        std::process::exit(1);
    });
    let data = fs::read(&file).unwrap();
    if data.len() < 4 || &data[..4] != b"GIF8" {
        eprintln!("{} is not a GIF file", file.display());
        std::process::exit(1);
    }
    println!("{}", base64::engine::general_purpose::STANDARD.encode(&data));
}
