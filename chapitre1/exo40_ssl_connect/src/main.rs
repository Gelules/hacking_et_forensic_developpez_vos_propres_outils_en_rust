use native_tls::TlsConnector;
use std::error::Error;
use std::io::{self, Write};
use std::net::TcpStream;
use std::time::Duration;

fn main() -> Result<(), Box<dyn Error>> {
    let host = std::env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    let (name, port) = match host.split_once(':') {
        Some((name, port)) if !port.contains(':') => (name, port.parse().map_err(|_| "port invalide")?),
        _ => (host.as_str(), 443),
    };
    let stream = TcpStream::connect((name, port))?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    let mut tls = TlsConnector::new()?.connect(name, stream).map_err(|e| format!("Connexion TLS refusée: {e}"))?;
    writeln!(io::stdout(), "Connexion SSL établie")?;
    write!(tls, "GET / HTTP/1.0\r\nHost: {host}\r\n\r\n")?;
    let received = io::copy(&mut tls, &mut io::stdout());
    writeln!(io::stdout())?;
    received.map_err(|e| format!("Fin de connexion anormale, réponse peut-être incomplète: {e}"))?;
    Ok(())
}
