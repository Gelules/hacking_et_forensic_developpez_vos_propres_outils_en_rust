use std::io::{self, Read, Write};
use std::net::TcpStream;

fn fetch(stream: &mut TcpStream, out: &mut impl Write) -> io::Result<()> {
    stream.write_all(b"GET / HTTP/1.0\r\nHost: www.google.com\r\n\r\n")?;
    // Une seule lecture, comme dans le livre (page 5) : la page entière est le sujet d'exo03.
    let mut buf = [0u8; 2048];
    let n = stream.read(&mut buf)?;
    out.write_all(&buf[..n])?;
    out.flush()
}

fn main() {
    let mut stream = TcpStream::connect("www.google.com:80").expect("Connexion impossible");
    fetch(&mut stream, &mut io::stdout()).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::Duration;

    #[test]
    fn affiche_les_octets_recus_sans_attendre_la_fermeture() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        server.write_all(b"HTTP/1.0 200 OK\r\n\r\ncaf\xe9").unwrap();

        let mut out = Vec::new();
        fetch(&mut stream, &mut out).unwrap();

        assert_eq!(out, b"HTTP/1.0 200 OK\r\n\r\ncaf\xe9");
    }
}
