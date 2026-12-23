// Port of chap5_script1.py - Open an image and display its info

use image::GenericImageView;
use std::env;

fn main() {
    let path = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script01_image_info <image_file>");
        std::process::exit(1);
    });

    let img = image::open(&path).unwrap_or_else(|e| {
        eprintln!("Failed to open {path}: {e}");
        std::process::exit(1);
    });

    let (w, h) = img.dimensions();
    let color = img.color();
    println!("{path}: {w}x{h} {:?}", color);
}
