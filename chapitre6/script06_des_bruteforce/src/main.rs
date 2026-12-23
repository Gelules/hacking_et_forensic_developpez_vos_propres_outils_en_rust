use base64::Engine;
use des::cipher::{BlockDecrypt, KeyInit};
use des::Des;
use std::fs;
use std::io::{self, Write};

fn main() {
    let mut ciphertext_b64 = std::env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script06_des_bruteforce <ciphertext_base64>");
        std::process::exit(1);
    }).into_encoded_bytes();
    let key_file = fs::read("keys.txt").unwrap_or_else(|e| {
        eprintln!("Fichier keys.txt requis: {e}");
        std::process::exit(1);
    });
    // decodestring ignore tout ce qui n'est pas de l'alphabet base64.
    ciphertext_b64.retain(|c| c.is_ascii_alphanumeric() || b"+/=".contains(c));
    let ciphertext = base64::engine::general_purpose::STANDARD.decode(&ciphertext_b64).unwrap_or_else(|e| {
        eprintln!("Chiffré en base64 invalide: {e}");
        std::process::exit(1);
    });
    if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(8) {
        eprintln!("Chiffré de {} octets : il en faut un multiple de 8", ciphertext.len());
        std::process::exit(1);
    }
    let thresh = 0.9;
    let mut incomplet = false;
    let mut trouve = false;
    for key_line in key_file.split(|&c| c == b'\n') {
        // Un « \r » final n'est pas retiré : ce peut être le huitième octet de la clé.
        if matches!(key_line, b"" | b"\r") { continue; }
        let Some(key) = key_line.first_chunk::<8>() else {
            eprintln!("Clé de moins de 8 octets ignorée: {}", key_line.escape_ascii()); incomplet = true;
            continue;
        };
        let cipher = Des::new(key.into());
        let mut decrypted = ciphertext.clone();
        for block in decrypted.as_chunks_mut::<8>().0 {
            cipher.decrypt_block(block.into());
        }
        // isspace compte aussi la tabulation verticale, contrairement à is_ascii_whitespace.
        let found: f64 = decrypted.iter().filter(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'\t'..=b'\r')).count() as f64;
        if found / decrypted.len() as f64 > thresh {
            let label = format!("DES({})=", key.escape_ascii());
            io::stdout().write_all(&[label.as_bytes(), &decrypted, b"\n"].concat()).unwrap();
            trouve = true;
        }
    }
    if !trouve { eprintln!("Aucune clé ne donne un texte fait à plus de 90 % de lettres sans accent, de chiffres et de blancs"); }
    if incomplet || !trouve { std::process::exit(1); }
}
