//! Dialogue POP3 (RFC 1939), partagé avec exo39 et script13.

use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub struct Pop3<S>(BufReader<S>);

impl<S: Read + Write> Pop3<S> {
    /// Lit la bannière, puis s'identifie.
    pub fn login(stream: S, user: &str, pass: &str) -> io::Result<Self> {
        let mut pop = Pop3(BufReader::new(stream));
        pop.status()?;
        pop.command(&format!("USER {user}"))?;
        pop.command(&format!("PASS {pass}"))?;
        Ok(pop)
    }

    /// Envoie une commande et rend la ligne de réponse.
    pub fn command(&mut self, command: &str) -> io::Result<String> {
        // en un seul envoi : coupée en deux, elle attendrait 40 ms (algorithme de Nagle)
        self.0.get_mut().write_all(format!("{command}\r\n").as_bytes())?;
        self.status()
    }

    /// Envoie une commande et rend la ligne de réponse, puis les octets qui la suivent.
    pub fn multiline(&mut self, command: &str) -> io::Result<(String, Vec<u8>)> {
        let status = self.command(command)?;
        let mut data = Vec::new();
        loop {
            let line = self.line()?;
            match line.as_slice() {
                b".\r\n" | b".\n" => return Ok((status, data)),
                // le serveur double un point en début de ligne
                [b'.', b'.', ..] => data.extend_from_slice(&line[1..]),
                _ => data.extend_from_slice(&line),
            }
        }
    }

    fn status(&mut self) -> io::Result<String> {
        let line = self.line()?;
        let status = String::from_utf8_lossy(&line).trim_end().to_string();
        if status.starts_with("+OK") {
            Ok(status)
        } else {
            Err(io::Error::other(status))
        }
    }

    fn line(&mut self) -> io::Result<Vec<u8>> {
        let mut line = Vec::new();
        match self.0.read_until(b'\n', &mut line) {
            Ok(_) if line.ends_with(b"\n") => Ok(line),
            Ok(_) => Err(io::Error::other("connexion coupée par le serveur")),
            Err(e) if e.kind() == ErrorKind::WouldBlock => Err(io::Error::other("aucune réponse du serveur")),
            Err(e) => Err(e),
        }
    }
}

/// Se connecte à « serveur[:port] », et rend aussi le nom du serveur, que TLS vérifie.
pub fn connect(server: &str, default_port: u16) -> io::Result<(&str, TcpStream)> {
    let (host, port) = match server.split_once(':') {
        Some((host, port)) if !port.contains(':') => (host, port.parse().expect("port invalide")),
        _ => (server, default_port),
    };
    let stream = TcpStream::connect((host, port))?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    Ok((host, stream))
}
