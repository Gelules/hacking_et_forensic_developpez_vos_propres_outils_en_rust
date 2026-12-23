fn rot13(s: &str) -> String {
    s.chars().map(|c| match c {
        'a'..='m' | 'A'..='M' => (c as u8 + 13) as char,
        'n'..='z' | 'N'..='Z' => (c as u8 - 13) as char,
        _ => c,
    }).collect()
}

fn main() {
    let text = std::env::args().nth(1).unwrap_or_else(|| "Essai de texte".into());
    println!("{}", rot13(&text));
}
