use image::{RgbImage, Rgb};
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <image_in> <message> <image_out>", args[0]);
        std::process::exit(1);
    }
    let img = image::open(&args[1]).unwrap().to_rgb8();
    let (w, h) = img.dimensions();
    let message = args[2].as_bytes();
    let len = message.len();
    if len > 255 {
        eprintln!("Message trop long ({len} octets, max 255)");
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
    out.save(&args[3]).unwrap();
    println!("Message caché dans {}", args[3]);
}
