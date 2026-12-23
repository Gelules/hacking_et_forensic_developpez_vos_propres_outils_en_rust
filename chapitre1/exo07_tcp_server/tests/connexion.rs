use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};

struct Tool(Child);

impl Drop for Tool {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn affiche_l_adresse_de_chaque_client() {
    let mut tool = Tool(
        Command::new(env!("CARGO_BIN_EXE_exo07_tcp_server")).stdout(Stdio::piped()).spawn().unwrap(),
    );
    let mut lines = BufReader::new(tool.0.stdout.take().unwrap()).lines();
    lines.next().expect("le port 5555 doit être libre").unwrap();

    for _ in 0..2 {
        let client = TcpStream::connect("127.0.0.1:5555").unwrap();
        let expected = format!("Client connecté: {}", client.local_addr().unwrap());
        assert_eq!(lines.next().unwrap().unwrap(), expected);
    }
}
