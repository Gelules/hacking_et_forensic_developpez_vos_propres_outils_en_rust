use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpStream;

// RFC 959, 4.2 : une réponse ouverte par « 230-… » continue jusqu'à la ligne « 230 … ».
fn show_response(reader: &mut impl BufRead, out: &mut impl Write) -> io::Result<()> {
    let mut code = Vec::new();
    loop {
        let mut line = Vec::new();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "connexion fermée par le serveur"));
        }
        out.write_all(&line)?;
        if code.is_empty() {
            if line.get(3) != Some(&b'-') {
                return Ok(());
            }
            code.extend(&line[..3]);
        } else if line.starts_with(&code) && line.get(3).is_none_or(u8::is_ascii_whitespace) {
            return Ok(());
        }
    }
}

fn session(mut stream: TcpStream, out: &mut impl Write) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    show_response(&mut reader, out)?;
    for command in ["USER anonymous\r\n", "PASS toto@tata.fr\r\n", "HELP\r\n"] {
        stream.write_all(command.as_bytes())?;
        show_response(&mut reader, out)?;
    }
    stream.write_all(b"QUIT\r\n")
}

fn main() {
    let stream = TcpStream::connect("ftp.gnu.org:21").expect("Connexion impossible");
    session(stream, &mut io::stdout()).expect("Session FTP interrompue");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn affiche_les_reponses_entieres_et_envoie_les_commandes_du_livre() {
        // Deux écarts à la norme sont admis : un code collé au texte et un code final seul.
        let replies: [&[u8]; 4] = [
            b"220-Serveur de l'universit\xe9\r\n220 Pr\xeat\r\n",
            b"331Mot de passe ?\r\n",
            b"230-\r\n   Bienvenue\r\n2300 fichiers\r\n500 Mo disponibles\r\n230 Connect\xe9\r\n",
            b"214-Commandes :\r\n USER PASS HELP QUIT\r\n214\r\n",
        ];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(socket.try_clone().unwrap()).lines();
            replies.map(|reply| {
                socket.write_all(reply).unwrap();
                lines.next().unwrap().unwrap()
            })
        });

        let mut out = Vec::new();
        session(stream, &mut out).unwrap();

        assert_eq!(out, replies.concat());
        assert_eq!(server.join().unwrap(), ["USER anonymous", "PASS toto@tata.fr", "HELP", "QUIT"]);
    }

    #[test]
    fn signale_une_connexion_fermee_en_cours_de_reponse() {
        let mut out = Vec::new();
        assert!(show_response(&mut &b"230-Bienvenue\r\n"[..], &mut out).is_err());
        assert_eq!(out, b"230-Bienvenue\r\n");
    }
}
