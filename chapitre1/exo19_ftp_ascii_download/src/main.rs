use std::error::Error;
use std::fs;
use std::path::Path;
use suppaftp::types::{FileType, FormatControl};
use suppaftp::{FtpStream, Mode};

#[cfg(test)]
mod tests;

fn run(address: &str, local: &Path) -> Result<usize, Box<dyn Error>> {
    let mut ftp = FtpStream::connect(address)?;
    if ftp.get_ref().peer_addr()?.is_ipv6() {
        ftp.set_mode(Mode::ExtendedPassive);
    }
    ftp.login("anonymous", "anonymous@")?;
    ftp.transfer_type(FileType::Ascii(FormatControl::Default))?;
    let content = ftp.retr_as_buffer("welcome.msg")?.into_inner();
    let mut text = Vec::with_capacity(content.len() + 1);
    for line in content.split_inclusive(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r\n").or(line.strip_suffix(b"\n")).unwrap_or(line);
        text.extend_from_slice(line);
        text.push(b'\n');
    }
    fs::write(local, &text)?;
    ftp.quit()?;
    Ok(text.len())
}

fn main() {
    match run("ftp.gnu.org:21", Path::new("welcome.msg")) {
        Ok(size) => println!("Fichier welcome.msg téléchargé ({size} octets)"),
        Err(e) => {
            eprintln!("Erreur: {e}");
            std::process::exit(1);
        }
    }
}
