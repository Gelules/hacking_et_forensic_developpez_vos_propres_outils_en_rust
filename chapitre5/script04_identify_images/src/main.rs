// Port of chap5_script4.py - Identify images (format, dimensions, color type)

use image::GenericImageView;
use std::env;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage: script04_identify_images <file1> [file2] ...");
        std::process::exit(1);
    }

    for infile in &args {
        if let Ok(img) = image::open(infile) {
            let (w, h) = img.dimensions();
            let color = img.color();
            let format = image::ImageFormat::from_path(infile)
                .map(|f| format!("{f:?}"))
                .unwrap_or_else(|_| "Unknown".into());
            println!("{infile} {format} {w}x{h} {color:?}");
        }
    }
}
