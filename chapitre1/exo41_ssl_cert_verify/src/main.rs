use native_tls::TlsConnector;
use std::io::{Read, Write};
use std::net::TcpStream;

fn main() {
    let host = std::env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    let connector = TlsConnector::builder()
        .danger_accept_invalid_certs(false)
        .build()
        .unwrap();
    let stream = TcpStream::connect(format!("{host}:443")).unwrap();
    match connector.connect(&host, stream) {
        Ok(mut tls) => {
            println!("Certificat vérifié pour {host}");
            if let Ok(cert) = tls.peer_certificate() {
                if let Some(cert) = cert {
                    println!("Certificat DER: {} octets", cert.to_der().unwrap().len());
                }
            }
            write!(tls, "GET / HTTP/1.0\r\nHost: {host}\r\n\r\n").unwrap();
            let mut buf = [0u8; 4096];
            let n = tls.read(&mut buf).unwrap_or(0);
            let first_line = String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("").to_string();
            println!("Réponse: {first_line}");
        }
        Err(e) => eprintln!("Erreur de vérification du certificat: {e}"),
    }
}
