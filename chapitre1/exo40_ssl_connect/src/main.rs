use native_tls::TlsConnector;
use std::error::Error;
use std::io::{self, Write};
use std::net::TcpStream;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 2 {
        eprintln!("Usage: {} [hôte[:port]]", args[0]);
        eprintln!("Contrairement à l'exemple du livre, le certificat du serveur est vérifié.");
        std::process::exit(1);
    }
    let host = args.get(1).map_or("www.google.com", String::as_str);
    let (name, port) = match host.split_once(':').map(|(name, port)| (name, port.parse())) {
        Some((name, Ok(port))) => (name, port),
        _ => (host, 443),
    };
    let stream = TcpStream::connect((name, port))?;
    let mut tls = TlsConnector::new()?.connect(name, stream).map_err(|e| format!("Connexion TLS refusée: {e}"))?;
    println!("Connexion SSL établie");
    write!(tls, "GET / HTTP/1.0\r\nHost: {host}\r\n\r\n")?;
    let received = io::copy(&mut tls, &mut io::stdout());
    println!();
    received.map_err(|e| format!("Fin de connexion anormale, réponse peut-être incomplète: {e}"))?;
    Ok(())
}
