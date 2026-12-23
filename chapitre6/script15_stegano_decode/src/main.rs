use std::env;

fn main() {
    let file = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script15_stegano_decode <image>");
        std::process::exit(1);
    });
    let img = image::open(&file).unwrap().to_rgb8();
    let (w, h) = img.dimensions();
    let mut bits = Vec::new();
    for y in 0..h {
        for x in 0..w {
            bits.push(img.get_pixel(x, y)[0] & 1);
        }
    }
    if bits.len() < 8 { return; }
    let len: usize = bits[..8].iter().fold(0usize, |acc, &b| (acc << 1) | b as usize);
    let needed = 8 + len * 8;
    if bits.len() < needed { return; }
    let mut message = String::new();
    for k in 0..len {
        let start = 8 + k * 8;
        let byte: u8 = bits[start..start + 8].iter().fold(0u8, |acc, &b| (acc << 1) | b);
        message.push(byte as char);
    }
    println!("{message}");
}
