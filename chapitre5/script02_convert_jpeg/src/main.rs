// Port of chap5-script2.py - Convert image files to JPEG

use std::env;
use std::path::Path;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage: script02_convert_jpeg <file1> [file2] ...");
        std::process::exit(1);
    }

    for infile in &args {
        let p = Path::new(infile);
        let outfile = p.with_extension("jpg");
        if p == outfile {
            continue;
        }
        match image::open(infile) {
            Ok(img) => {
                img.save(&outfile).unwrap_or_else(|e| {
                    eprintln!("Cannot convert {infile}: {e}");
                });
                println!("{infile} -> {}", outfile.display());
            }
            Err(e) => eprintln!("Cannot open {infile}: {e}"),
        }
    }
}
