use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Faux serveur POP3 : une réponse par commande reçue, puis il coupe. Rend les commandes reçues.
fn server(replies: &'static [&'static [u8]]) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let mut commands = BufReader::new(client.try_clone().unwrap()).lines();
        let mut received = Vec::new();
        client.write_all(b"+OK pret\r\n").unwrap();
        for reply in replies {
            let Some(Ok(command)) = commands.next() else { break };
            received.push(command);
            client.write_all(reply).unwrap();
        }
        received
    });
    (addr, received)
}

/// Lance l'outil, et le tue s'il n'a pas fini en 5 secondes.
fn run(server: &str) -> Output {
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo38_pop3_retrieve"))
        .args([server, "moi", "secret"])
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
    tool.wait_with_output().unwrap()
}

#[test]
fn shows_every_message_as_sent() {
    let (addr, received) = server(&[
        b"+OK\r\n",
        b"+OK\r\n",
        b"+OK 2 49\r\n",
        b"+OK un\r\nSubject: un\r\n\r\n..point\r\n . \r\nD\xe9j\xe0\r\n.\r\n",
        b"+OK deux\r\nSubject: deux\r\n.\r\n",
        b"+OK\r\n",
    ]);
    let out = run(&addr);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        received.join().unwrap(),
        ["USER moi", "PASS secret", "STAT", "RETR 1", "RETR 2", "QUIT"]
    );
    let expected = b"Nombre de mails: 2\nTaille totale: 49\n\
        +OK un\nSubject: un\r\n\r\n.point\r\n . \r\nD\xe9j\xe0\r\n34 octets\n\
        +OK deux\nSubject: deux\r\n15 octets\n";
    assert_eq!(out.stdout.escape_ascii().to_string(), expected.escape_ascii().to_string());
}

#[test]
fn refused_or_cut_replies_are_failures() {
    let cases: [(&[&[u8]], &str); 4] = [
        (&[b"+OK\r\n", b"-ERR mot de passe refuse\r\n"], "mot de passe refuse"),
        (&[b"+OK\r\n", b"+OK\r\n", b"+OK bizarre\r\n"], "bizarre"),
        (&[b"+OK\r\n", b"+OK\r\n", b"+OK 1 9\r\n", b"-ERR absent\r\n"], "absent"),
        (&[b"+OK\r\n", b"+OK\r\n", b"+OK 1 9\r\n", b"+OK\r\nSubject: un\r\nTo"], "coupée"),
    ];
    for (replies, reason) in cases {
        let (addr, _received) = server(replies);
        let out = run(&addr);
        assert_eq!(out.status.code(), Some(1), "{reason}: {out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(reason), "{reason}: {out:?}");
    }
}
