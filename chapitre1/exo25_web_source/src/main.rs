fn main() {
    let url = std::env::args().nth(1).unwrap_or_else(|| "http://www.google.com".into());
    let body = reqwest::blocking::get(&url).unwrap().text().unwrap();
    println!("{body}");
}
