use std::io::{self, Read, Write};
use std::net::TcpStream;

fn receive(stream: &mut impl Read, out: &mut impl Write) -> io::Result<()> {
    let mut buf = [0u8; 4096];
    loop {
        match stream.read(&mut buf)? {
            0 => return out.flush(),
            n => out.write_all(&buf[..n])?,
        }
    }
}

fn main() {
    let mut stream = TcpStream::connect("www.google.com:80").expect("Connexion impossible");
    stream.write_all(b"GET / HTTP/1.0\r\nHost: www.google.com\r\n\r\n").unwrap();
    receive(&mut stream, &mut io::stdout()).expect("Réponse incomplète");
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Interrupted;

    impl Read for Interrupted {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::ConnectionReset.into())
        }
    }

    #[test]
    fn affiche_a_l_identique_un_caractere_coupe_entre_deux_lectures() {
        let mut stream = (&b"caf\xc3"[..]).chain(&b"\xa9 \xe9"[..]);
        let mut out = io::BufWriter::new(Vec::new());
        receive(&mut stream, &mut out).unwrap();
        // get_ref() ne montre que ce qui est vraiment sorti du tampon.
        assert_eq!(out.get_ref(), b"caf\xc3\xa9 \xe9");
    }

    #[test]
    fn signale_une_page_interrompue_apres_avoir_affiche_le_debut() {
        let mut stream = (&b"debut"[..]).chain(Interrupted);
        let mut out = Vec::new();
        let error = receive(&mut stream, &mut out).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
        assert_eq!(out, b"debut");
    }
}
