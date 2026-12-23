use std::error::Error;
use std::io::{self, Write};
use suppaftp::FtpStream;

#[cfg(test)]
mod tests;

fn run(address: &str, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let mut ftp = FtpStream::connect(address)?;
    writeln!(out, "Bonjour: {}", ftp.get_welcome_msg().unwrap_or_default().replace('\r', ""))?;
    ftp.login("anonymous", "anonymous@")?;
    writeln!(out, "Connecté au serveur FTP")?;
    writeln!(out, "Répertoire courant: {}", ftp.pwd()?)?;
    ftp.quit()?;
    Ok(())
}

fn main() {
    if let Err(e) = run("ftp.gnu.org:21", &mut io::stdout()) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}
