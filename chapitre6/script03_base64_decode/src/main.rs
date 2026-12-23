use base64::engine::{GeneralPurpose, GeneralPurposeConfig};
use base64::{alphabet, Engine};
use std::io::{self, BufRead, Write};

// Aussi tolérant que decodestring sur les bits inutilisés du dernier symbole.
const BASE64: GeneralPurpose =
    GeneralPurpose::new(&alphabet::STANDARD, GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true));

fn main() {
    print!("Entrez le message en base 64: ");
    io::stdout().flush().unwrap();
    let mut input = Vec::new();
    io::stdin().lock().read_until(b'\n', &mut input).unwrap();
    // decodestring ignore tout ce qui n'est pas de l'alphabet base64.
    input.retain(|c| c.is_ascii_alphanumeric() || b"+/=".contains(c));
    match BASE64.decode(input) {
        Ok(decoded) => io::stdout().write_all(&[b"Message original: ", &decoded[..], b"\n"].concat()).unwrap(),
        Err(e) => {
            eprintln!("Erreur de décodage: {e}");
            std::process::exit(1);
        }
    }
}
