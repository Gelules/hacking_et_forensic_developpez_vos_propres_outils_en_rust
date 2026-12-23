use std::io::{BufRead, BufReader, Read};
use std::net::TcpStream;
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
fn affiche_le_client_et_se_termine_sans_attendre_qu_il_parle() {
    let mut tool = Tool(
        Command::new(env!("CARGO_BIN_EXE_exo08_tcp_accept")).stdout(Stdio::piped()).spawn().unwrap(),
    );
    let mut lines = BufReader::new(tool.0.stdout.take().unwrap()).lines();
    lines.next().expect("le port 5555 doit être libre").unwrap();

    let mut client = TcpStream::connect("127.0.0.1:5555").unwrap();
    client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    client.read_to_end(&mut Vec::new()).expect("le serveur attend encore après 2 s");

    let expected = format!("Connexion de {}", client.local_addr().unwrap());
    assert_eq!(lines.next().unwrap().unwrap(), expected);
    assert!(tool.0.wait().unwrap().success());
}
