use std::error::Error;
use std::io::{self, Read, Write};
use suppaftp::{FtpStream, Mode, Status};

#[cfg(test)]
mod tests;

fn run(address: &str, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let mut ftp = FtpStream::connect(address)?;
    if ftp.get_ref().peer_addr()?.is_ipv6() {
        ftp.set_mode(Mode::ExtendedPassive);
    }
    ftp.login("anonymous", "anonymous@")?;
    // nlst() décode en UTF-8 et altère les autres noms : on lit les octets.
    let (_, mut stream) = ftp.custom_data_command("NLST", &[Status::AboutToSend, Status::AlreadyOpen])?;
    let mut list = Vec::new();
    stream.read_to_end(&mut list)?;
    stream.finish()?;
    let mut entries: Vec<&[u8]> = list
        .split_inclusive(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r\n").or(line.strip_suffix(b"\n")).unwrap_or(line))
        .collect();
    entries.sort();
    writeln!(out, "{} entrées:", entries.len())?;
    for entry in entries {
        out.write_all(entry)?;
        writeln!(out)?;
    }
    ftp.quit()?;
    Ok(())
}

fn main() {
    if let Err(e) = run("ftp.gnu.org:21", &mut io::stdout()) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}
