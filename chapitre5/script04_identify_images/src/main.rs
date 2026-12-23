// Port of chap5_script4.py - Identify images (format, dimensions, color type)

use image::{ImageDecoder, ImageReader};
use std::env;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage: script04_identify_images <file1> [file2] ...");
        return ExitCode::FAILURE;
    }

    let mut code = ExitCode::SUCCESS;
    for infile in &args {
        match identify(Path::new(infile)) {
            Ok(info) => println!("{} {info}", infile.display()),
            Err(e) => {
                eprintln!("{}: {e}", infile.display());
                code = ExitCode::FAILURE;
            }
        }
    }
    code
}

fn identify(infile: &Path) -> Result<String, Box<dyn Error>> {
    let reader = ImageReader::open(infile)?.with_guessed_format()?;
    let format = reader.format().ok_or("format non reconnu")?;
    let decoder = reader.into_decoder()?;
    let (w, h) = decoder.dimensions();
    Ok(format!("{format:?} {w}x{h} {:?}", decoder.original_color_type()))
}
