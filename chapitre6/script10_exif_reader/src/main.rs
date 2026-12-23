use exif::{Error, Exif, Field, In, Reader, Value};
use std::env;
use std::fs::File;
use std::io::BufReader;
use std::process::ExitCode;

fn main() -> ExitCode {
    let file = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script10_exif_reader <image>");
        std::process::exit(1);
    });
    let f = File::open(&file).unwrap_or_else(|e| {
        eprintln!("{}: {e}", file.display());
        std::process::exit(1);
    });

    let mut code = ExitCode::SUCCESS;
    let exif = Reader::new()
        .continue_on_error(true)
        .read_from_container(&mut BufReader::new(f))
        .or_else(|e| {
            e.distill_partial_result(|errors| {
                for e in errors {
                    eprintln!("Lecture EXIF partielle: {e}");
                }
                code = ExitCode::FAILURE;
            })
        });
    match exif {
        Ok(exif) => {
            for field in exif.fields().filter(|f| f.ifd_num == In::PRIMARY) {
                println!("{}: {}", field.tag, show(field, &exif));
            }
        }
        Err(e) => {
            match e {
                Error::NotFound(_) => eprintln!("Pas de données EXIF: {e}"),
                _ => eprintln!("Lecture EXIF impossible: {e}"),
            }
            code = ExitCode::FAILURE;
        }
    }
    code
}

// La crate exif affiche « é » en « \xc3\xa9 ».
fn show(field: &Field, exif: &Exif) -> String {
    match &field.value {
        Value::Ascii(texts) if !texts.concat().is_ascii() => {
            let texts = texts.iter().map(|text| match std::str::from_utf8(text) {
                Ok(text) => format!("{text:?}"),
                Err(_) => Value::Ascii(vec![text.clone()]).display_as(field.tag).to_string(),
            });
            texts.collect::<Vec<_>>().join(", ")
        }
        _ => field.display_value().with_unit(exif).to_string(),
    }
}
