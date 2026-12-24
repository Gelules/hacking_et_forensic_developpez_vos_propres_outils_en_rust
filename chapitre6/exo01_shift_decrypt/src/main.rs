use std::env;

fn main() {
    let default = concat!(
        "nkxtg uwt nc ugewtkvg kphqtocvkswg gv ng gvjkecn ",
        "jcemkpi : vqwv kphqtocvkekgp ugpukdknkug cw eqpegrv ",
        "fg nc ugewtkvg kphqtocvkswg ocku pqxkeg qw fgdwvcpv ",
        "fcpu ng fqockpg fg nc ugewtkvg fgu uauvgogu ",
        "f\u{2019}kphqtocvkqpu. Sqp cfcig guv crrtgpftg ngu ",
        "cvvcswgu rqwt okgwz ug fghgpftg.",
    );
    let text = env::args().nth(1).unwrap_or_else(|| default.to_string());

    let decrypted: String = text
        .chars()
        .map(|c| match c {
            'a'..='z' => (b'a' + (c as u8 - b'a' + 24) % 26) as char,
            _ => c,
        })
        .collect();

    println!("{decrypted}");
}
