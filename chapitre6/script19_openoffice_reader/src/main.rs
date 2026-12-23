use regex::Regex;
use std::env;
use std::fs::File;
use std::io::Read;

fn read_odt(path: &str, text_only: bool) -> String {
    let f = File::open(path).unwrap();
    let mut archive = zip::ZipArchive::new(f).unwrap();
    let mut content_xml = String::new();
    archive.by_name("content.xml").unwrap().read_to_string(&mut content_xml).unwrap();
    if text_only {
        let re = Regex::new(r"<[^>]*>").unwrap();
        let text = re.replace_all(&content_xml, " ");
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        content_xml
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <fichier.odt> [--xml]", args[0]);
        std::process::exit(1);
    }
    let xml_mode = args.get(2).map_or(false, |a| a == "--xml");
    println!("{}", read_odt(&args[1], !xml_mode));
}
