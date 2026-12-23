use std::error::Error;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use suppaftp::types::FileType;
use suppaftp::{FtpStream, Mode, Status};

#[cfg(test)]
mod tests;

fn run(address: &str, local: &Path, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let mut ftp = FtpStream::connect(address)?;
    if ftp.get_ref().peer_addr()?.is_ipv6() {
        ftp.set_mode(Mode::ExtendedPassive);
    }
    ftp.login("anonymous", "anonymous@")?;
    ftp.transfer_type(FileType::Binary)?;
    let (reply, mut stream) =
        ftp.custom_data_command("RETR welcome.msg", &[Status::AboutToSend, Status::AlreadyOpen])?;
    // Comme ftplib : la taille vient de la réponse « 150 … (N bytes) », si le serveur la donne.
    let reply = String::from_utf8_lossy(&reply.body);
    let total = reply
        .rsplit_once(" bytes)")
        .and_then(|(start, _)| start.rsplit_once('('))
        .and_then(|(_, size)| size.parse::<usize>().ok());
    let mut data = Vec::new();
    while (&mut stream).take(2048).read_to_end(&mut data)? > 0 {
        let received = data.len();
        match total {
            Some(total) => {
                let percent = 100.0 * received as f64 / total as f64;
                writeln!(out, "Réception de {received} sur {total} octets ({percent:.1}%)")?
            }
            None => writeln!(out, "Réception de {received} octets")?,
        }
    }
    stream.finish()?;
    fs::write(local, &data)?;
    writeln!(out, "Fichier téléchargé ({} octets)", data.len())?;
    ftp.quit()?;
    Ok(())
}

fn main() {
    if let Err(e) = run("ftp.gnu.org:21", Path::new("download.txt"), &mut io::stdout()) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}
