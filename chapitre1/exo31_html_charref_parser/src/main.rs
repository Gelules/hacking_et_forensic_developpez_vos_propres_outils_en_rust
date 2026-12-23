use scraper::{Html, Selector};

fn main() {
    let url = std::env::args().nth(1).unwrap_or_else(|| "http://www.google.com".into());
    let body = reqwest::blocking::get(&url).unwrap().text().unwrap();
    let doc = Html::parse_document(&body);
    let sel = Selector::parse("a[href]").unwrap();
    println!("Liens trouvés:");
    for el in doc.select(&sel) {
        if let Some(href) = el.value().attr("href") {
            println!("  {} -> {}", el.text().collect::<String>(), href);
        }
    }
}
