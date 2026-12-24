// Fuzzing FTP avec blocs Sulley (p. 201-203)
// Se connecte à un serveur FTP, s'identifie, puis fuzze la commande
// STOR (et optionnellement d'autres) avec des chaînes croissantes.
// Équivalent de fuzzer_ability.py.

use std::env;
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::net::TcpStream;
use std::thread;
use std::time::Duration;

fn recv_reply(reader: &mut BufReader<TcpStream>) -> io::Result<String> {
    let mut reply = Vec::new();
    loop {
        let start = reply.len();
        reader.read_until(b'\n', &mut reply).map_err(|e| match e.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut => {
                io::Error::new(ErrorKind::TimedOut, "timeout")
            }
            _ => e,
        })?;
        let line = &reply[start..];
        if !line.ends_with(b"\n") {
            return Err(io::Error::new(
                ErrorKind::UnexpectedEof,
                "connexion fermée",
            ));
        }
        let last = |c: &u8| c.is_ascii_whitespace() || start == 0 && *c != b'-';
        if line.get(..3) == reply.get(..3) && line.get(3).is_none_or(last) {
            return Ok(String::from_utf8_lossy(&reply).trim_end().to_string());
        }
    }
}

fn send_cmd(reader: &mut BufReader<TcpStream>, cmd: &str) -> io::Result<String> {
    reader.get_mut().write_all(cmd.as_bytes())?;
    reader.get_mut().write_all(b"\r\n")?;
    recv_reply(reader)
}

fn fuzz_longueurs() -> Vec<String> {
    let mut v = Vec::new();
    for &n in &[1, 10, 100, 256, 512, 1024, 2048, 4096, 8192, 16384, 65535] {
        v.push("A".repeat(n));
    }
    v
}

fn ouvrir_session(
    cible: &str,
    user: &str,
    pass: &str,
) -> io::Result<BufReader<TcpStream>> {
    let stream = TcpStream::connect(cible)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(stream);
    let banner = recv_reply(&mut reader)?;
    eprintln!("Banner: {banner}");
    let r = send_cmd(&mut reader, &format!("USER {user}"))?;
    if !r.starts_with("331") && !r.starts_with("230") {
        return Err(io::Error::other(format!("USER refusé : {r}")));
    }
    let r = send_cmd(&mut reader, &format!("PASS {pass}"))?;
    if !r.starts_with("230") {
        return Err(io::Error::other(format!("PASS refusé : {r}")));
    }
    Ok(reader)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <hôte:port> <user> <pass> [commandes...]", args[0]);
        eprintln!("Par défaut : STOR. Exemples de commandes : STOR MKD CWD DELE RMD");
        std::process::exit(1);
    }
    let cible = &args[1];
    let user = &args[2];
    let pass = &args[3];
    let commandes: Vec<&str> = if args.len() > 4 {
        args[4..].iter().map(|s| s.as_str()).collect()
    } else {
        vec!["STOR"]
    };

    let mutations = fuzz_longueurs();
    let mut compteur = 0usize;

    for cmd in &commandes {
        eprintln!("=== Fuzzing {cmd} ===");
        for (i, mutation) in mutations.iter().enumerate() {
            compteur += 1;
            // Nouvelle connexion pour chaque essai (le serveur peut avoir planté).
            let mut reader = match ouvrir_session(cible, user, pass) {
                Ok(r) => r,
                Err(e) => {
                    println!("[{compteur}] {cmd} ({}o) → connexion impossible : {e}", mutation.len());
                    // Attendre un peu, le serveur redémarre peut-être.
                    thread::sleep(Duration::from_millis(250));
                    continue;
                }
            };
            match send_cmd(&mut reader, &format!("{cmd} {mutation}")) {
                Ok(r) => {
                    if i % 3 == 0 {
                        eprintln!("[{compteur}] {cmd} ({}o) → {r}", mutation.len());
                    }
                }
                Err(e) => {
                    println!("[{compteur}] {cmd} ({}o) → {e} (crash ?)", mutation.len());
                }
            }
            let _ = send_cmd(&mut reader, "QUIT");
        }
    }
    eprintln!("{compteur} mutations envoyées.");
}
