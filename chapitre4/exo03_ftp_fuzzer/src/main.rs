// Port of Script_final_ftp_fuzzing.py - FTP fuzzer
// Sends MKD, CWD, STOR commands with increasingly long arguments to find buffer overflows

use std::env;
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::net::TcpStream;
use std::time::Duration;

/// Lit une réponse entière, en octets : « 220-… » se termine par « 220 … » (RFC 959, 4.2).
fn recv_reply(stream: &mut BufReader<TcpStream>) -> io::Result<String> {
    let mut reply = Vec::new();
    loop {
        let start = reply.len();
        stream.read_until(b'\n', &mut reply).map_err(|e| match e.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut => io::Error::new(ErrorKind::TimedOut, "aucune réponse en 5 s"),
            _ => e,
        })?;
        let line = &reply[start..];
        if !line.ends_with(b"\n") {
            return Err(io::Error::new(ErrorKind::UnexpectedEof, "connexion fermée par le serveur"));
        }
        // Dans une réponse « 220-… », « 220 … » est la dernière ligne, pas « 2200 fichiers »
        let last = |c: &u8| c.is_ascii_whitespace() || start == 0 && *c != b'-';
        if line.get(..3) == reply.get(..3) && line.get(3).is_none_or(last) {
            return Ok(String::from_utf8_lossy(&reply).trim_end().to_string());
        }
    }
}

/// Ouvre une session et y envoie `command`. En cas d'erreur, `command` n'est pas partie.
fn send_command(address: &str, user: &str, pass: &str, command: &str) -> io::Result<BufReader<TcpStream>> {
    let stream = TcpStream::connect(address)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut stream = BufReader::new(stream);
    let mut open = false;
    for line in [&format!("USER {user}"), &format!("PASS {pass}"), command] {
        let reply = recv_reply(&mut stream)?;
        // Si USER suffit à ouvrir la session (230), un serveur peut répondre 503 à PASS.
        if !reply.starts_with(['2', '3']) && !(open && reply.starts_with("503")) {
            return Err(io::Error::new(ErrorKind::PermissionDenied, format!("session refusée, {reply}")));
        }
        open = reply.starts_with("230");
        // Une seule écriture : un serveur simple prend chaque recv() pour une commande.
        stream.get_mut().write_all(format!("{line}\r\n").as_bytes())?;
    }
    Ok(stream)
}

/// La session ne s'ouvre plus : seule la dernière charge envoyée peut être en cause.
fn stop(last: &str, error: io::Error) -> ! {
    if last.is_empty() || error.kind() == ErrorKind::PermissionDenied {
        eprintln!("Erreur: {error} (dernière charge envoyée: {})", if last.is_empty() { "aucune" } else { last });
        std::process::exit(1);
    }
    println!("  CRASH at {last}! Le serveur ne répond plus ({error})");
    std::process::exit(0);
}

/// « hôte » ou « hôte:port » ; une adresse IPv6 nue contient plusieurs « : ».
fn address(host: &str) -> String {
    let port = if host.matches(':').count() == 1 || host.contains("]:") { "" } else { ":21" };
    format!("{host}{port}")
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: exo03_ftp_fuzzer <host[:port]> [user] [pass]   (ftp/ftp par défaut)");
        std::process::exit(1);
    }

    let address = address(&args[1]);
    let user = args.get(2).map_or("ftp", String::as_str);
    let pass = args.get(3).map_or("ftp", String::as_str);

    let mut last = String::new();
    for cmd in ["MKD", "CWD", "STOR"] {
        println!("Fuzzing {cmd}...");
        for size in (10..=2000).step_by(10) {
            // Comme dans le livre, l'argument commence par une espace, comptée dans sa taille.
            let argument = format!(" {}", "A".repeat(size));
            let mut stream = send_command(&address, user, pass, &format!("{cmd} {argument}"))
                .unwrap_or_else(|e| stop(&last, e));
            last = format!("{} bytes for {cmd}", argument.len());
            match recv_reply(&mut stream) {
                Ok(reply) => println!("  {cmd} with {} bytes: {reply}", argument.len()),
                Err(e) => {
                    println!("  CRASH at {last}! ({e})");
                    break;
                }
            }
            // Un serveur touché peut ne tomber qu'au QUIT : on attend qu'il l'ait traité.
            let _ = stream.get_mut().write_all(b"QUIT\r\n");
            let _ = recv_reply(&mut stream);
        }
        // Le serveur a pu tomber, même après avoir répondu à la dernière charge.
        send_command(&address, user, pass, "QUIT").unwrap_or_else(|e| stop(&last, e));
    }

    println!("Fuzzing complete.");
}

#[test]
fn port_21_is_the_default() {
    let addresses = ["hote", "hote:2121", "::1", "[::1]:2121"].map(address);
    assert_eq!(addresses, ["hote:21", "hote:2121", "::1:21", "[::1]:2121"]);
}
