use std::env;
use std::fs::File;
use std::io::BufReader;

fn main() {
    let file = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script10_exif_reader <image>");
        std::process::exit(1);
    });
    let f = match File::open(&file) { Ok(f) => f, Err(e) => { eprintln!("{file}: {e}"); std::process::exit(1); } };
    let mut reader = BufReader::new(f);
    let exif = exif::Reader::new().read_from_container(&mut reader);
    match exif {
        Ok(exif) => {
            for field in exif.fields() {
                println!("{}: {}", field.tag, field.display_value().with_unit(&exif));
            }
        }
        Err(e) => eprintln!("Pas de données EXIF: {e}"),
    }
}
