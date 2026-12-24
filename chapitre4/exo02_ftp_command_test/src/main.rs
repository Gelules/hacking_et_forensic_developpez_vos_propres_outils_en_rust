// Port of script_commande_ftp.py - FTP command test
// Connects, authenticates, sends PWD command, and disconnects

use std::env;
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::net::TcpStream;

/// Affiche une réponse entière, en octets : « 220-… » se termine par « 220 … » (RFC 959, 4.2).
/// Rend vrai pour 230 : si USER suffit à ouvrir la session, un serveur peut répondre 503 à PASS.
fn show_reply(stream: &mut BufReader<TcpStream>, open: bool) -> io::Result<bool> {
    let mut reply = Vec::new();
    loop {
        let start = reply.len();
        stream.read_until(b'\n', &mut reply)?;
        let line = &reply[start..];
        io::stdout().write_all(line)?;
        if !line.ends_with(b"\n") {
            return Err(io::Error::new(ErrorKind::UnexpectedEof, "connexion fermée par le serveur"));
        }
        // Dans une réponse « 220-… », « 220 … » est la dernière ligne, pas « 2200 fichiers »
        let last = |c: &u8| c.is_ascii_whitespace() || start == 0 && *c != b'-';
        if line.get(..3) == reply.get(..3) && line.get(3).is_none_or(last) {
            break;
        }
    }
    if !matches!(reply[0], b'2' | b'3') && !(open && reply.starts_with(b"503")) {
        return Err(io::Error::other(format!("refus du serveur, {}", String::from_utf8_lossy(&reply).trim_end())));
    }
    Ok(reply.starts_with(b"230"))
}

fn run(address: &str, user: &str, pass: &str) -> io::Result<()> {
    let mut stream = BufReader::new(TcpStream::connect(address)?);
    let mut open = show_reply(&mut stream, false)?;
    for command in [&format!("USER {user}"), &format!("PASS {pass}"), "PWD"] {
        stream.get_mut().write_all(format!("{command}\r\n").as_bytes())?;
        open = show_reply(&mut stream, open && command != "PWD")?;
    }
    // Le livre n'attend pas de réponse à QUIT : son absence n'est pas un échec.
    let _ = stream.get_mut().write_all(b"QUIT\r\n");
    let _ = show_reply(&mut stream, false);
    Ok(())
}

/// « hôte » ou « hôte:port » ; une adresse IPv6 nue contient plusieurs « : ».
fn address(host: &str) -> String {
    let port = if host.matches(':').count() == 1 || host.contains("]:") { "" } else { ":21" };
    format!("{host}{port}")
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: exo02_ftp_command_test <host[:port]> <user> <pass>");
        std::process::exit(1);
    }

    if let Err(e) = run(&address(&args[1]), &args[2], &args[3]) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }

    println!("FTP command test complete.");
}

#[test]
fn port_21_is_the_default() {
    let addresses = ["hote", "hote:2121", "::1", "[::1]:2121"].map(address);
    assert_eq!(addresses, ["hote:21", "hote:2121", "::1:21", "[::1]:2121"]);
}
