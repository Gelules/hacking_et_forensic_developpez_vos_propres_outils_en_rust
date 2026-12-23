use std::error::Error;
use std::io::{self, BufRead, BufReader, Write};
use std::time::Duration;
use suppaftp::{FtpStream, Mode, Status};

#[cfg(test)]
mod tests;

fn run(address: &str, patience: Duration, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let mut ftp = FtpStream::connect(address)?;
    // Sans limite, un serveur qui ne confirme jamais le transfert bloquerait l'outil.
    ftp.get_ref().set_read_timeout(Some(patience))?;
    if ftp.get_ref().peer_addr()?.is_ipv6() {
        ftp.set_mode(Mode::ExtendedPassive);
    }
    // Comme ftplib : de l'adresse annoncée par PASV, seul le port sert.
    ftp.set_passive_nat_workaround(true);
    ftp.login("anonymous", "anonymous@")?;
    // nlst() décode en UTF-8 et altère les autres noms : on lit les octets.
    let (_, mut stream) = ftp.custom_data_command("NLST", &[Status::AboutToSend, Status::AlreadyOpen])?;
    let mut entries = Vec::new();
    for line in BufReader::new(&mut stream).split(b'\n') {
        let line = line?;
        entries.push(line.strip_suffix(b"\r").unwrap_or(&line).to_vec());
    }
    stream.finish()?;
    entries.sort();
    writeln!(out, "{} entrées:", entries.len())?;
    for entry in entries {
        out.write_all(&entry)?;
        writeln!(out)?;
    }
    ftp.quit()?;
    Ok(())
}

fn main() {
    if let Err(e) = run("ftp.gnu.org:21", Duration::from_secs(60), &mut io::stdout()) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}
