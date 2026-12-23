use std::io::Read;

fn main() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    let mail = mailparse::parse_mail(input.as_bytes()).unwrap();
    println!("*** Headers du message ***");
    for header in &mail.headers {
        println!("{}: {}", header.get_key(), header.get_value());
    }
    println!("{}", "-".repeat(78));
    if let Some(subject) = mail.headers.iter().find(|h| h.get_key().to_lowercase() == "subject") {
        println!("Sujet: {}", subject.get_value());
    }
    println!("{}", "-".repeat(78));
    println!("Corps du message:");
    println!("{}", mail.get_body().unwrap_or_default());
}
