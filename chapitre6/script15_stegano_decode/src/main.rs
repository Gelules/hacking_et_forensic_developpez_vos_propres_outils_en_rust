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
    let bits: Vec<u8> = img.pixels().map(|p| p[0] & 1).collect();
    let bytes: Vec<u8> = bits.as_chunks::<8>().0.iter().map(|b| b.iter().fold(0, |acc, bit| (acc << 1) | bit)).collect();
    // Un octet de longueur, puis le message.
    let Some(message) = bytes.split_first().and_then(|(&len, rest)| rest.get(..len.into())) else {
        eprintln!("{}: pas de message complet dans cette image", file.display());
        return ExitCode::FAILURE;
    };
    if let Err(e) = io::stdout().write_all(&[message, b"\n"].concat()) {
        eprintln!("Affichage impossible: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn read(path: &Path) -> ImageResult<RgbImage> {
    Ok(ImageReader::open(path)?.with_guessed_format()?.decode()?.to_rgb8())
}
