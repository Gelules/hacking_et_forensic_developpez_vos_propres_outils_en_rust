use image::{ImageError, ImageFormat, ImageReader, ImageResult, Rgb, RgbImage};
use std::io::{BufReader, ErrorKind};
use std::path::Path;
use std::{env, fs::File};
use zune_jpeg::{errors::DecodeErrors, zune_core::options::DecoderOptions, JpegDecoder};

fn main() {
    let args: Vec<_> = env::args_os().collect();
    if args.len() < 4 {
        eprintln!("Usage: script14_stegano_encode <image_in> <message> <image_out.png>");
        std::process::exit(1);
    }
    let img = read(Path::new(&args[1])).unwrap_or_else(|e| {
        eprintln!("{}: {e}", args[1].display());
        std::process::exit(1);
    });
    let (w, h) = img.dimensions();
    let message = args[2].as_encoded_bytes();
    let len = message.len();
    // Un bit par pixel : 8 pour la longueur, puis 8 par octet.
    let pixels = img.pixels().len();
    if len > 255 || 8 + 8 * len > pixels {
        let max = (pixels / 8).saturating_sub(1).min(255);
        eprintln!("Message trop long ({len} octets, max {max} dans cette image de {w}x{h})");
        std::process::exit(1);
    }
    let len_bits: Vec<u8> = (0..8).rev().map(|i| ((len >> i) & 1) as u8).collect();
    let msg_bits: Vec<u8> = message.iter()
        .flat_map(|b| (0..8).rev().map(move |i| (b >> i) & 1))
        .collect();
    let all_bits: Vec<u8> = [len_bits, msg_bits].concat();
    let mut out = RgbImage::new(w, h);
    let mut bit_idx = 0;
    for y in 0..h {
        for x in 0..w {
            let pixel = img.get_pixel(x, y);
            let mut r = pixel[0];
            if bit_idx < all_bits.len() {
                r = (r & 0xFE) | all_bits[bit_idx];
                bit_idx += 1;
            }
            out.put_pixel(x, y, Rgb([r, pixel[1], pixel[2]]));
        }
    }
    // Toujours en PNG, comme le livre : JPEG et GIF détruiraient le message.
    out.save_with_format(&args[3], ImageFormat::Png).unwrap_or_else(|e| {
        eprintln!("{}: {e}", args[3].display());
        std::process::exit(1);
    });
    println!("Message caché dans {}, au format PNG", args[3].display());
}

fn read(path: &Path) -> ImageResult<RgbImage> {
    let img = ImageReader::open(path)?.with_guessed_format()?.decode()?;
    if is_truncated(File::open(path)?).unwrap_or(false) {
        return Err(ImageError::IoError(ErrorKind::UnexpectedEof.into()));
    }
    Ok(img.to_rgb8())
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
        _ => decoder.decode().is_err() && decoder.decoded_scanlines() != decoder.info().map(|i| i.height.into()),
    })
}
