use std::io::{self, Write};

const TEXTE: &str = "nkxtg uwt nc ugewtkvg kphqtocvkswg gv ng gvjkecn jcemkpi : vqwv kphqtocvkekgp ugpukdknkug cw eqpegrv \
    fg nc ugewtkvg kphqtocvkswg ocku pqxkeg qw fgdwvcpv fcpu ng fqockpg fg nc ugewtkvg fgu uauvgogu f'kphqtocvkqpu. \
    Sqp cfcig guv crrtgpftg ngu cvvcswgu rqwt okgwz ug fghgpftg.";

fn decrypte(c: u8) -> u8 {
    match c {
        b'a'..=b'b' => c + 24,
        b'c'..=b'z' => c - 2,
        _ => c,
    }
}

fn main() {
    let texte = std::env::args_os().nth(1).unwrap_or_else(|| TEXTE.into());
    let mut clair: Vec<u8> = texte.into_encoded_bytes().into_iter().map(decrypte).collect();
    clair.push(b'\n');
    io::stdout().write_all(&clair).unwrap();
}
