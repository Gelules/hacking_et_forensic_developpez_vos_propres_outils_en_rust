use base64::Engine;
use std::fs;

fn main() {
    let message = "Editions ENI";
    fs::write("out.txt", message).unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(message.as_bytes());
    fs::write("out.b64", &encoded).unwrap();
    let decoded_bytes = base64::engine::general_purpose::STANDARD.decode(&encoded).unwrap();
    fs::write("out_decoded.txt", &decoded_bytes).unwrap();
    println!("original: {:?}", message);
    println!("encoded message: {:?}", encoded);
    println!("decoded message: {:?}", String::from_utf8_lossy(&decoded_bytes));
}
