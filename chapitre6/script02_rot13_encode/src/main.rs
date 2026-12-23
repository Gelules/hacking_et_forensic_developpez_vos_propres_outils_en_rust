use std::io::{self, Write};

fn rot13(c: u8) -> u8 {
    match c {
        b'a'..=b'm' | b'A'..=b'M' => c + 13,
        b'n'..=b'z' | b'N'..=b'Z' => c - 13,
        _ => c,
    }
}

fn main() {
    let text = std::env::args_os().nth(1).unwrap_or_else(|| "Essai de texte".into());
    let mut encoded: Vec<u8> = text.into_encoded_bytes().into_iter().map(rot13).collect();
    encoded.push(b'\n');
    io::stdout().write_all(&encoded).unwrap();
}
