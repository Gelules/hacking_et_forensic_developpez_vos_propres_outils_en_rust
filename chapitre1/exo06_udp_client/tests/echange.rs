use std::io::{Read, Write};
use std::net::UdpSocket;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Tool(Child);

impl Drop for Tool {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn envoie_la_saisie_au_port_demande_et_affiche_les_reponses() {
    let server = UdpSocket::bind("127.0.0.1:0").unwrap();
    server.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut tool = Tool(
        Command::new(env!("CARGO_BIN_EXE_exo06_udp_client"))
            .args(["127.0.0.1", &server.local_addr().unwrap().port().to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let _ = tool.0.stdin.take().unwrap().write_all(b"caf\xe9\n");

    let mut buf = [0; 64];
    let (n, client) = server.recv_from(&mut buf).expect("le serveur n'a rien reçu");
    assert_eq!(&buf[..n], b"caf\xe9");

    let long = [b'\xe9'; 3000];
    // Un datagramme vide termine la boucle de réception, comme dans le livre (page 9).
    for reply in [&long[..], b"suite", b""] {
        server.send_to(reply, client).unwrap();
    }
    let mut output = Vec::new();
    tool.0.stdout.take().unwrap().read_to_end(&mut output).unwrap();
    assert!(output.ends_with(&[&long[..], b"\nsuite\n"].concat()));
    assert!(tool.0.wait().unwrap().success());
}
