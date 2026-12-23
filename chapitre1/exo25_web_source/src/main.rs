use std::error::Error;
use std::io::{stdout, Write};

fn main() -> Result<(), Box<dyn Error>> {
    let url = std::env::args().nth(1).unwrap_or_else(|| "http://www.google.com".into());
    // Par défaut, reqwest::blocking abandonne après 30 s
    let client = reqwest::blocking::Client::builder().timeout(None).build()?;
    let mut page = client.get(&url).send()?.error_for_status()?;
    let received = page.copy_to(&mut stdout());
    stdout().flush()?;
    received?;
    Ok(())
}
