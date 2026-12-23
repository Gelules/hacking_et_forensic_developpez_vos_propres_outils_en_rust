use image::{ImageError, ImageFormat, ImageReader, ImageResult, Rgb, RgbImage};
use std::io::ErrorKind;
use std::path::Path;
use std::{env, fs};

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
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    if reader.format() == Some(ImageFormat::Jpeg) && is_truncated(&fs::read(path)?) {
        return Err(ImageError::IoError(ErrorKind::UnexpectedEof.into()));
    }
    Ok(reader.decode()?.to_rgb8())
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
