use std::error::Error;
use std::fs;
use std::io::BufRead;
use std::path::Path;
use suppaftp::types::{FileType, FormatControl};
use suppaftp::{FtpStream, Mode};

#[cfg(test)]
mod tests;

fn run(address: &str, local: &Path) -> Result<(), Box<dyn Error>> {
    let mut ftp = FtpStream::connect(address)?;
    if ftp.get_ref().peer_addr()?.is_ipv6() {
        ftp.set_mode(Mode::ExtendedPassive);
    }
    // Comme ftplib : de l'adresse annoncée par PASV, seul le port sert.
    ftp.set_passive_nat_workaround(true);
    ftp.login("anonymous", "anonymous@")?;
    ftp.transfer_type(FileType::Ascii(FormatControl::Default))?;
    let mut text = Vec::new();
    for line in ftp.retr_as_buffer("welcome.msg")?.split(b'\n') {
        let line = line?;
        text.extend_from_slice(line.strip_suffix(b"\r").unwrap_or(&line));
        text.push(b'\n');
    }
    fs::write(local, &text)?;
    println!("Fichier welcome.msg téléchargé ({} octets)", text.len());
    ftp.quit()?;
    Ok(())
}

fn main() {
    if let Err(e) = run("ftp.gnu.org:21", Path::new("welcome.msg")) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}
