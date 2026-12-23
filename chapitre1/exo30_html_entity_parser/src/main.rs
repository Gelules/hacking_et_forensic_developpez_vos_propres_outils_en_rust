use scraper::{Html, Selector};

fn main() {
    let url = std::env::args().nth(1).unwrap_or_else(|| "http://www.google.com".into());
    let body = reqwest::blocking::get(&url).unwrap().text().unwrap();
    let doc = Html::parse_document(&body);
    let sel = Selector::parse("title").unwrap();
    for el in doc.select(&sel) {
        println!("Titre (avec entités décodées): {}", el.inner_html());
    }
}
