use md5::{Md5, Digest};

fn main() {
    let input = std::env::args_os().nth(1).unwrap_or_else(|| "Editions ENI".into());
    let digest = Md5::digest(input.as_encoded_bytes());
    println!("{}", hex::encode(digest));
}
