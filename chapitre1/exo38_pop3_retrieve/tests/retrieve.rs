use exo38_pop3_retrieve::{connect, Pop3};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::Duration;

/// Lance l'outil contre un faux serveur POP3 qui envoie d'avance toutes ses réponses, puis coupe.
/// L'outil est tué s'il n'a pas fini en 5 secondes. Rend sa sortie et les commandes reçues.
fn run(replies: &'static [u8]) -> (Output, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        client.write_all(replies).ok();
        client.shutdown(Shutdown::Write).ok();
        let mut received = String::new();
        client.read_to_string(&mut received).ok();
        received
    });
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo38_pop3_retrieve"))
        .args([&addr, "moi", "secret"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    for _ in 0..500 {
        if tool.try_wait().unwrap().is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    tool.kill().ok();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(&addr).ok();
    (tool.wait_with_output().unwrap(), received.join().unwrap())
}

#[test]
fn shows_every_message_as_sent() {
    // le second message n'a que des LF, et le serveur coupe sans répondre à QUIT
    let (out, received) = run(b"+OK pret\r\n+OK\r\n+OK\r\n+OK 2 49\r\n\
        +OK un\r\nSubject: un\r\n\r\n..point\r\n . \r\nD\xe9j\xe0\r\n.\r\n\
        +OK deux\nSubject: deux\n.\n");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(received, "USER moi\r\nPASS secret\r\nSTAT\r\nRETR 1\r\nRETR 2\r\nQUIT\r\n");
    let expected = b"Nombre de mails: 2\nTaille totale: 49\n\
        +OK un\nSubject: un\r\n\r\n.point\r\n . \r\nD\xe9j\xe0\r\n34 octets\n\
        +OK deux\nSubject: deux\n14 octets\n";
    assert_eq!(out.stdout.escape_ascii().to_string(), expected.escape_ascii().to_string());
}

#[test]
fn refused_or_cut_replies_are_failures() {
    let cases: [(&[u8], &str); 4] = [
        (b"+OK pret\r\n+OK\r\n-ERR mot de passe refuse\r\n", "mot de passe refuse"),
        (b"+OK pret\r\n+OK\r\n+OK\r\n+OK bizarre\r\n", "bizarre"),
        (b"+OK pret\r\n+OK\r\n+OK\r\n+OK 1 9\r\n-ERR absent\r\n", "absent"),
        (b"+OK pret\r\n+OK\r\n+OK\r\n+OK 1 9\r\n+OK\r\nSubject: un\r\nTo", "coupée"),
    ];
    for (replies, reason) in cases {
        let (out, _) = run(replies);
        assert_eq!(out.status.code(), Some(1), "{reason}: {out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(reason), "{reason}: {out:?}");
    }
}

#[test]
fn silent_server_is_a_failure() {
    // en IPv4 si la machine n'a pas IPv6
    let listener = TcpListener::bind("[::1]:0").or_else(|_| TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap();
    let server = address.ip().to_string();
    let (host, stream) = connect(&server, address.port()).unwrap();
    assert_eq!(host, server);
    assert!(stream.read_timeout().unwrap().is_some());
    stream.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    let error = Pop3::login(stream, "moi", "secret").err().unwrap();
    assert_eq!(error.to_string(), "aucune réponse du serveur");
}
