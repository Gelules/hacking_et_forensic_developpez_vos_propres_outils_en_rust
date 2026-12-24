// Port of chap5_script3.py - Create JPEG thumbnails (128x128 at most)

use image::{imageops::FilterType, ImageError, ImageFormat, ImageReader, ImageResult};
use std::io::{BufReader, Cursor, ErrorKind};
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs, fs::File};
use zune_jpeg::{errors::DecodeErrors, zune_core::options::DecoderOptions, JpegDecoder};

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
    let mut img = ImageReader::open(infile)?.with_guessed_format()?.decode()?;
    if is_truncated(File::open(infile)?).unwrap_or(false) {
        return Err(ImageError::IoError(ErrorKind::UnexpectedEof.into()));
    }
    if img.width() > 128 || img.height() > 128 {
        // thumbnail() éclaircit de 128 les images à virgule flottante.
        img = img.resize(128, 128, FilterType::Triangle);
    }
    // save() perd l'erreur d'un disque plein : encoder en mémoire, puis écrire.
    let mut jpeg = Cursor::new(Vec::new());
    img.write_to(&mut jpeg, ImageFormat::Jpeg)?;
    Ok(fs::write(outfile, jpeg.into_inner())?)
}

// La crate image complète en gris un JPEG tronqué, sans rien signaler.
fn is_truncated(file: File) -> Result<bool, DecodeErrors> {
    let options = DecoderOptions::default().set_strict_mode(true).set_max_width(usize::MAX).set_max_height(usize::MAX);
    let mut decoder = JpegDecoder::new_with_options(BufReader::new(file), options);
    decoder.decode_headers()?;
    let mut data = Vec::new();
    decoder.inner_reader().read_all(&mut data)?;
    // Première marque impossible dans une image : FFD9 termine celle-ci, FFD8 en commence une autre.
    Ok(match data.windows(2).find(|w| matches!(w, [0xFF, 1..=0xBF | 0xD8 | 0xD9])) {
        Some([_, 0xD9]) => false,
        Some([_, 0xD8]) => true,
        // Une copie interrompue finit souvent par des zéros, que le décodeur prendrait pour la suite de l'image.
        _ if data.ends_with(&[0; 16]) => true,
        _ => decoder.decode().is_err() && decoder.decoded_scanlines() != decoder.info().map(|i| i.height.into()),
    })
}
