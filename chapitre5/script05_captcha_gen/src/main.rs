// Port of chap5_script5.py - Generate a simple captcha image

use ab_glyph::FontRef;
use image::{Rgb, RgbImage};
use imageproc::drawing::draw_text_mut;
use rand::Rng;
use std::env;

fn main() {
    let output = env::args().nth(1).unwrap_or_else(|| "captcha.png".to_string());
    let chars: Vec<char> = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789"
        .chars()
        .collect();
    let mut rng = rand::thread_rng();

    let mut img = RgbImage::from_pixel(300, 80, Rgb([220, 210, 190]));

    let font_data = include_bytes!("/usr/share/fonts/TTF/DejaVuSans-Bold.ttf");
    let font = FontRef::try_from_slice(font_data).unwrap_or_else(|e| {
        eprintln!("Failed to load font: {e}");
        std::process::exit(1);
    });

    let scale = 40.0;
    let mut text = String::new();
    for i in 0..6 {
        let ch = chars[rng.gen_range(0..chars.len())];
        text.push(ch);
        let x = 20 + i as i32 * 45 + rng.gen_range(-5i32..5);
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

    img.save(&output).expect("Failed to save captcha");
    println!("Captcha saved to {output} (text: {text})");
}
