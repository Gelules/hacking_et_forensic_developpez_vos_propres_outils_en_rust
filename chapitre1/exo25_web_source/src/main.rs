use std::error::Error;
use std::io::{stdout, Write};

fn main() -> Result<(), Box<dyn Error>> {
    let url = std::env::args().nth(1).unwrap_or_else(|| "http://www.google.com".into());
    // copy_to() attend chaque bloc 30 s au plus, sans limite pour la page entière
    let mut page = reqwest::blocking::get(&url)?.error_for_status()?;
    let received = page.copy_to(&mut stdout());
    stdout().flush()?;
    received?;
    Ok(())
}
