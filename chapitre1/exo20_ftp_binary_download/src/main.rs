use std::error::Error;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;
use suppaftp::types::FileType;
use suppaftp::{FtpStream, Mode};

#[cfg(test)]
mod tests;

fn run(address: &str, patience: Duration, local: &Path, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let mut ftp = FtpStream::connect(address)?;
    // Sans limite, un serveur qui ne confirme jamais le transfert bloquerait l'outil.
    ftp.get_ref().set_read_timeout(Some(patience))?;
    if ftp.get_ref().peer_addr()?.is_ipv6() {
        ftp.set_mode(Mode::ExtendedPassive);
    }
    // Comme ftplib : de l'adresse annoncée par PASV, seul le port sert.
    ftp.set_passive_nat_workaround(true);
    ftp.login("anonymous", "anonymous@")?;
    ftp.transfer_type(FileType::Binary)?;
    // Comme dans le livre, 0 veut dire que la taille est inconnue.
    let total = ftp.size("welcome.msg").unwrap_or(0);
    let mut stream = ftp.retr_as_stream("welcome.msg")?;
    let mut data = Vec::new();
    while (&mut stream).take(2048).read_to_end(&mut data)? > 0 {
        let received = data.len();
        if total > 0 {
            let percent = 100.0 * received as f64 / total as f64;
            writeln!(out, "Réception de {received} sur {total} octets ({percent:.1}%)")?;
        } else {
            writeln!(out, "Réception de {received} octets")?;
        }
    }
    stream.finish()?;
    if data.len() < total {
        return Err(format!("fichier incomplet: {} octets sur {total}", data.len()).into());
    }
    fs::write(local, &data)?;
    writeln!(out, "Fichier téléchargé ({} octets)", data.len())?;
    ftp.quit()?;
    Ok(())
}

fn main() {
    if let Err(e) = run("ftp.gnu.org:21", Duration::from_secs(60), Path::new("download.txt"), &mut io::stdout()) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}
