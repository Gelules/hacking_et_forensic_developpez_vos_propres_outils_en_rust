use lopdf::Document;
use std::env;
use walkdir::WalkDir;

fn get_info_string(doc: &Document, key: &[u8]) -> Option<String> {
    let trailer = &doc.trailer;
    let info_ref = trailer.get(b"Info").ok()?.as_reference().ok()?;
    let info = doc.get_object(info_ref).ok()?;
    let dict = info.as_dict().ok()?;
    let val = dict.get(key).ok()?;
    Some(String::from_utf8_lossy(val.as_str().ok()?).to_string())
}

fn main() {
    let dir = env::args().nth(1).unwrap_or_else(|| ".".into());
    for entry in WalkDir::new(&dir).into_iter().flatten() {
        let path = entry.path();
        if path.extension().map_or(false, |e| e == "pdf") {
            if let Ok(doc) = Document::load(path) {
                let pages = doc.get_pages().len();
                let author = get_info_string(&doc, b"Author").unwrap_or_default();
                if pages > 5 && author.to_uppercase().contains("ENI") {
                    println!("Matched:{}-{} pages", path.display(), pages);
                }
            }
        }
    }
}
