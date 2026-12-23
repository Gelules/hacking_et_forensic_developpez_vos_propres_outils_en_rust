fn main() {
    let params = [("q", "rust programming"), ("hl", "fr")];
    let url = reqwest::Url::parse_with_params("https://www.google.com/search", &params).unwrap();
    println!("URL: {url}");
    let body = reqwest::blocking::get(url).unwrap().text().unwrap();
    println!("Taille de la réponse: {} octets", body.len());
}
