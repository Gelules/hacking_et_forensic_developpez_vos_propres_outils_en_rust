use lopdf::xref::XrefRecovery;
use lopdf::{Document, Object};
use std::env;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use walkdir::WalkDir;

fn main() -> ExitCode {
    let dir = env::args_os().nth(1).unwrap_or_else(|| ".".into());
    let mut code = ExitCode::SUCCESS;
    for entry in WalkDir::new(&dir) {
        let result = match &entry {
            Ok(entry) => check(entry.path()).map_err(|e| format!("{}: {e}", entry.path().display())),
            Err(e) => Err(e.to_string()),
        };
        if let Err(e) = result {
            eprintln!("{e}");
            code = ExitCode::FAILURE;
        }
    }
    code
}

fn check(path: &Path) -> Result<(), Box<dyn Error>> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !name.contains(".pdf") || path.is_dir() {
        return Ok(());
    }
    // Lire un tube nommé ou un périphérique pourrait ne jamais finir.
    if !path.metadata()?.is_file() {
        return Err("pas un fichier ordinaire".into());
    }

    let doc = Document::load(path)?;
    if doc.is_encrypted() {
        return Err("PDF protégé par un mot de passe, non vérifié".into());
    }
    let pages = doc.get_pages().len();
    let info = doc.trailer.get_deref(b"Info", &doc).and_then(Object::as_dict);
    let author = match info.and_then(|info| info.get_deref(b"Author", &doc)).and_then(lopdf::decode_text_string) {
        Err(lopdf::Error::DictKey(_)) => String::new(), // pas d'auteur indiqué
        author => author.map_err(|e| format!("auteur illisible, PDF non vérifié: {e}"))?,
    };
    if pages > 5 && author.to_uppercase().contains("ENI") {
        println!("Matched:{}-{} pages", path.display(), pages);
    }

    // lopdf saute sans le dire les objets qu'il ne sait pas lire.
    let announced = announced_pages(&doc).ok();
    if doc.xref_recovery == Some(XrefRecovery::Reconstructed) || announced != Some(pages as i64) {
        return Err(format!("PDF endommagé, vérification incomplète ({pages} pages lues)").into());
    }
    Ok(())
}

fn announced_pages(doc: &Document) -> lopdf::Result<i64> {
    let root = doc.catalog()?.get_deref(b"Pages", doc)?.as_dict()?;
    root.get_deref(b"Count", doc)?.as_i64()
}
