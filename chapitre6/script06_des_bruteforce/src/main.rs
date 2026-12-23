#![allow(clippy::chunks_exact_to_as_chunks)]
use base64::Engine;
use des::Des;
use cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use std::fs;

fn main() {
    let key_file = fs::read_to_string("keys.txt").expect("Fichier keys.txt requis");
    let ciphertext_b64 = std::env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script06_des_bruteforce <ciphertext_base64>");
        std::process::exit(1);
    });
    let ciphertext = base64::engine::general_purpose::STANDARD.decode(&ciphertext_b64).unwrap();
    let thresh = 0.9;
    for key_line in key_file.lines() {
        let key = key_line.trim();
        if key.len() < 8 { continue; }
        let key_bytes: [u8; 8] = key.as_bytes()[..8].try_into().unwrap();
        let cipher = Des::new(&GenericArray::from(key_bytes));
        let mut decrypted = ciphertext.clone();
        for chunk in decrypted.chunks_exact_mut(8) {
            let mut block = GenericArray::clone_from_slice(chunk);
            cipher.decrypt_block(&mut block);
            chunk.copy_from_slice(&block);
        }
        let found: f64 = decrypted.iter().filter(|b| b.is_ascii_alphanumeric() || b.is_ascii_whitespace()).count() as f64;
        if found / decrypted.len() as f64 > thresh {
            println!("DES({})={}", &key[..8], String::from_utf8_lossy(&decrypted));
        }
    }
}
