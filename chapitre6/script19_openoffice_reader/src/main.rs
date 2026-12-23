use regex::Regex;
use std::env;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;

fn read_odt(path: &OsStr, text_only: bool) -> zip::result::ZipResult<String> {
    let mut archive = zip::ZipArchive::new(File::open(path)?)?;
    let mut content_xml = String::new();
    archive.by_name("content.xml")?.read_to_string(&mut content_xml)?;
    if text_only {
        let re = Regex::new(r"<[^>]*>").unwrap();
        let text = re.replace_all(&content_xml, " ");
        // &amp; en dernier, sinon « &amp;lt; », qui note le texte « &lt; », deviendrait « < ».
        Ok(text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
            .replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&"))
    } else {
        Ok(content_xml)
    }
}

fn main() {
    let (options, docs): (Vec<_>, Vec<_>) = env::args_os().skip(1).partition(|a| a == "--xml");
    if docs.is_empty() {
        eprintln!("Usage: script19_openoffice_reader [--xml] <document>...");
        std::process::exit(1);
    }
    let text_only = options.is_empty();
    let mut incomplet = false;
    for doc in &docs {
        match read_odt(doc, text_only) {
            Ok(text) if text_only => println!("Texte de {} :\n{text}", doc.display()),
            // Le nom à part, pour que la sortie reste le content.xml exact.
            Ok(xml) => { eprintln!("XML de {} :", doc.display()); println!("{xml}"); }
            Err(e) => { eprintln!("{}: {e}", doc.display()); incomplet = true; }
        }
    }
    if incomplet { std::process::exit(1); }
}
