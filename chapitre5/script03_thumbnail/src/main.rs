// Port of chap5_script3.py - Create JPEG thumbnails (128x128)

use std::env;
use std::path::Path;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage: script03_thumbnail <file1> [file2] ...");
        std::process::exit(1);
    }

    for infile in &args {
        let p = Path::new(infile);
        let stem = p.file_stem().unwrap_or_default().to_string_lossy();
        let outfile = p.with_file_name(format!("{stem}.thumbnail.jpg"));
        match image::open(infile) {
            Ok(img) => {
                let thumb = img.thumbnail(128, 128);
                thumb.save(&outfile).unwrap_or_else(|e| {
                    eprintln!("Cannot create thumbnail for {infile}: {e}");
                });
                println!("{infile} -> {}", outfile.display());
            }
            Err(e) => eprintln!("Cannot open {infile}: {e}"),
        }
    }
}
