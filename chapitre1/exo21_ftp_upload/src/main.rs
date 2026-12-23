use std::env;
use std::error::Error;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;
use std::time::Duration;
use suppaftp::types::FileType;
use suppaftp::{FtpStream, Mode};

/// « hôte » ou « hôte:port » ; une adresse IPv6 nue contient plusieurs « : ».
fn address(host: &str) -> String {
    let port = if host.matches(':').count() == 1 || host.contains("]:") { "" } else { ":21" };
    format!("{host}{port}")
}

fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let mut ftp = FtpStream::connect(address(&args[1]))?;
    // Un serveur muet bloquerait l'outil ; cinq minutes, car il peut tarder à confirmer un gros envoi.
    ftp.get_ref().set_read_timeout(Some(Duration::from_secs(300)))?;
    if ftp.get_ref().peer_addr()?.is_ipv6() {
        ftp.set_mode(Mode::ExtendedPassive);
    }
    // Comme ftplib : de l'adresse annoncée par PASV, seul le port sert.
    ftp.set_passive_nat_workaround(true);
    ftp.login(&args[2], &args[3])?;
    if let Some(dir) = args.get(5) {
        ftp.cwd(dir)?;
    }
    let mut content = BufReader::new(File::open(&args[4])?);
    // Un dossier s'ouvre mais ne se lit pas : l'erreur doit venir avant la création du fichier distant.
    content.fill_buf()?;
    let name = Path::new(&args[4]).file_name().and_then(|n| n.to_str()).ok_or("nom de fichier absent")?;
    ftp.transfer_type(FileType::Binary)?;
    let mut stream = ftp.put_with_stream(name)?;
    let sent = io::copy(&mut content, &mut stream);
    // La réponse du serveur d'abord : s'il a coupé l'envoi, elle dit pourquoi.
    stream.finish()?;
    sent?;
    println!("Fichier {name} uploadé");
    ftp.quit()?;
    Ok(())
}

fn main() {
    let Ok(args) = env::args_os().map(|arg| arg.into_string()).collect::<Result<Vec<_>, _>>() else {
        eprintln!("Erreur: les arguments doivent être en UTF-8");
        std::process::exit(1);
    };
    if args.len() < 5 {
        eprintln!("Usage: {} <serveur[:port]> <user> <pass> <fichier> [dossier distant]", args[0]);
        std::process::exit(1);
    }
    if let Err(e) = run(&args) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}

#[test]
fn port_21_is_the_default() {
    let addresses = ["hote", "hote:2121", "::1", "[::1]:2121"].map(address);
    assert_eq!(addresses, ["hote:21", "hote:2121", "::1:21", "[::1]:2121"]);
}
