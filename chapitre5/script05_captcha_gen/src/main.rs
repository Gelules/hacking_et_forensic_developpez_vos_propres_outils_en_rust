// Port of chap5_script5.py - Generate a simple captcha image

use ab_glyph::FontRef;
use image::{ImageFormat, ImageResult, Rgb, RgbImage};
use imageproc::drawing::draw_text_mut;
use rand::Rng;
use std::io::Cursor;
use std::path::Path;
use std::{env, fs};

fn main() {
    let mut args = env::args_os().skip(1);
    let output = args.next().unwrap_or_else(|| "captcha.png".into());
    let font_path = args
        .next()
        .unwrap_or_else(|| "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf".into());
    let chars: Vec<char> = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789"
        .chars()
        .collect();
    let mut rng = rand::thread_rng();

    let mut img = RgbImage::from_pixel(300, 80, Rgb([220, 210, 190]));

    let font_data = fs::read(&font_path).unwrap_or_else(|e| {
        eprintln!("Police {} illisible : {e}", font_path.display());
        eprintln!("Usage: script05_captcha_gen [sortie] [police.ttf]");
        std::process::exit(1);
    });
    let font = FontRef::try_from_slice(&font_data).unwrap_or_else(|e| {
        eprintln!("Police {} non valide : {e}", font_path.display());
        std::process::exit(1);
    });

    let scale = 40.0;
    let mut text = String::new();
    for i in 0..6 {
        let ch = chars[rng.gen_range(0..chars.len())];
        text.push(ch);
        let x = 20 + i * 45 + rng.gen_range(-5i32..5);
        let y = 15 + rng.gen_range(-10i32..10);
        let r = rng.gen_range(0u8..180);
        let g = rng.gen_range(0u8..180);
        let b = rng.gen_range(0u8..180);
        draw_text_mut(&mut img, Rgb([r, g, b]), x, y, scale, &font, &ch.to_string());
    }

    for _ in 0..500 {
        let x = rng.gen_range(0..300u32);
        let y = rng.gen_range(0..80u32);
        img.put_pixel(x, y, Rgb([rng.gen(), rng.gen(), rng.gen()]));
    }

    save(&img, Path::new(&output)).unwrap_or_else(|e| {
        eprintln!("Failed to save {}: {e}", output.display());
        std::process::exit(1);
    });
    println!("Captcha saved to {} (text: {text})", output.display());
}

// RgbImage::save() perd l'erreur d'un disque plein : encoder en mémoire, puis écrire.
fn save(img: &RgbImage, output: &Path) -> ImageResult<()> {
    let mut file = Cursor::new(Vec::new());
    img.write_to(&mut file, ImageFormat::from_path(output)?)?;
    Ok(fs::write(output, file.into_inner())?)
}
