// Port of chap5_script1.py - Open an image, display its info and show it

use image::{ImageDecoder, ImageReader};
use std::env;
use std::error::Error;
use std::path::Path;
use std::process::Command;

fn main() {
    let path = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script01_image_info <image_file>");
        std::process::exit(1);
    });

    if let Err(e) = show(Path::new(&path)) {
        eprintln!("Failed to open {}: {e}", path.display());
        std::process::exit(1);
    }
}

fn show(path: &Path) -> Result<(), Box<dyn Error>> {
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    let format = reader.format().ok_or("format non reconnu")?;
    let decoder = reader.into_decoder()?;
    let (w, h) = decoder.dimensions();
    println!("{}: {format:?} {w}x{h} {:?}", path.display(), decoder.original_color_type());

    let status = Command::new("xdg-open")
        .arg(path.canonicalize()?)
        .status()
        .map_err(|e| format!("xdg-open: {e}"))?;
    if !status.success() {
        return Err(format!("xdg-open: {status}").into());
    }
    Ok(())
}
