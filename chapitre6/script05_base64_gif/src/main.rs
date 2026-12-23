use base64::Engine;
use std::{env, fs};

fn main() {
    let file = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script05_base64_gif <fichier_gif>");
        std::process::exit(1);
    });
    let data = fs::read(&file).unwrap();
    if data.len() < 4 || &data[..4] != b"GIF8" {
        eprintln!("{file} is not a GIF file");
        std::process::exit(1);
    }
    println!("{}", base64::engine::general_purpose::STANDARD.encode(&data));
}
