use image::{ImageReader, ImageResult, RgbImage};
use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let file = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script15_stegano_decode <image>");
        std::process::exit(1);
    });
    let img = read(Path::new(&file)).unwrap_or_else(|e| {
        eprintln!("{}: {e}", file.display());
        std::process::exit(1);
    });
    let (w, h) = img.dimensions();
    let mut bits = Vec::new();
    for y in 0..h {
        for x in 0..w {
            bits.push(img.get_pixel(x, y)[0] & 1);
        }
    }
    let len: usize = bits.iter().take(8).fold(0usize, |acc, &b| (acc << 1) | b as usize);
    let needed = 8 + len * 8;
    if bits.len() < needed {
        eprintln!("{}: pas de message complet dans cette image", file.display());
        return ExitCode::FAILURE;
    }
    let mut message = Vec::new();
    for k in 0..len {
        let start = 8 + k * 8;
        let byte: u8 = bits[start..start + 8].iter().fold(0u8, |acc, &b| (acc << 1) | b);
        message.push(byte);
    }
    message.push(b'\n');
    if let Err(e) = io::stdout().write_all(&message) {
        eprintln!("Affichage impossible: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn read(path: &Path) -> ImageResult<RgbImage> {
    Ok(ImageReader::open(path)?.with_guessed_format()?.decode()?.to_rgb8())
}
