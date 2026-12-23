use exo29_html_title_parser::read_page;
use scraper::{Html, Selector};
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let source = std::env::args_os().nth(1).unwrap_or_else(|| "http://www.google.com".into());
    let doc = Html::parse_document(&read_page(&source)?);
    let sel = Selector::parse("a[href]").unwrap();
    println!("Liens trouvés:");
    for el in doc.select(&sel) {
        if let Some(href) = el.value().attr("href") {
            println!("  {} -> {}", el.text().collect::<String>(), href);
        }
    }
    Ok(())
}
