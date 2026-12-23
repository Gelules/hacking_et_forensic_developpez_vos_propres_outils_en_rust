// Port of chap5_script3.py - Create JPEG thumbnails (128x128 at most)

use image::{ImageError, ImageFormat, ImageReader, ImageResult};
use std::io::{Cursor, ErrorKind};
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage: script03_thumbnail <file1> [file2] ...");
        return ExitCode::FAILURE;
    }

    let mut code = ExitCode::SUCCESS;
    for infile in &args {
        let p = Path::new(infile);
        let outfile = p.with_extension("thumbnail");
        if p == outfile {
            continue;
        }
        match create_thumbnail(p, &outfile) {
            Ok(()) => println!("{} -> {}", p.display(), outfile.display()),
            Err(e) => {
                eprintln!("Cannot create thumbnail for {}: {e}", p.display());
                code = ExitCode::FAILURE;
            }
        }
    }
    code
}

fn create_thumbnail(infile: &Path, outfile: &Path) -> ImageResult<()> {
    let reader = ImageReader::open(infile)?.with_guessed_format()?;
    if reader.format() == Some(ImageFormat::Jpeg) && is_truncated(&fs::read(infile)?) {
        return Err(ImageError::IoError(ErrorKind::UnexpectedEof.into()));
    }
    let mut img = reader.decode()?;
    if img.width() > 128 || img.height() > 128 {
        img = img.thumbnail(128, 128);
    }
    // save() perd l'erreur d'un disque plein : encoder en mémoire, puis écrire.
    let mut jpeg = Cursor::new(Vec::new());
    img.write_to(&mut jpeg, ImageFormat::Jpeg)?;
    Ok(fs::write(outfile, jpeg.into_inner())?)
}

// La crate image complète en gris un JPEG tronqué, sans rien signaler.
fn is_truncated(jpeg: &[u8]) -> bool {
    let mut rest = jpeg.get(2..).unwrap_or_default();
    loop {
        rest = match rest {
            [0xFF, 0xDA, ..] => return !rest.windows(2).any(|w| w == [0xFF, 0xD9]),
            [0xFF, 0xFF, ..] => &rest[1..],
            [0xFF, _, hi, lo, ..] => {
                let len = usize::from(u16::from_be_bytes([*hi, *lo]));
                rest.get(2 + len..).unwrap_or_default()
            }
            _ => return false,
        }
    }
}
