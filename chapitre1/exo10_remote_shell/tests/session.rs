#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::Duration;

struct Tool(Child);

impl Drop for Tool {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start() -> (Tool, BufReader<ChildStdout>, TcpStream) {
    let mut tool = Tool(
        Command::new(env!("CARGO_BIN_EXE_exo10_remote_shell"))
            .arg("localhost:0")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut screen = BufReader::new(tool.0.stdout.take().unwrap());
    let mut line = String::new();
    screen.read_line(&mut line).unwrap();
    let addr = line.trim_end().strip_prefix("En écoute sur ").expect("l'outil n'écoute pas");
    let client = TcpStream::connect(addr).unwrap();
    client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    (tool, screen, client)
}

#[test]
fn le_mot_root_ouvre_un_seul_shell_relie_au_socket() {
    let (mut tool, _screen, mut client) = start();
    client.write_all(b"root\ncd /\npwd\necho $$ >&2\nread L\nligne lue\necho $L\necho deb").unwrap();
    thread::sleep(Duration::from_millis(200));
    client.write_all(b"ut\nexit\n").unwrap();

    let mut received = String::new();
    client.read_to_string(&mut received).unwrap();
    // Le shell a le numéro de processus de l'outil, qu'il a donc remplacé.
    assert_eq!(received, format!("Bonjour eni\n/\n{}\nligne lue\ndebut\n", tool.0.id()));
    assert!(tool.0.wait().unwrap().success());
}

#[test]
fn un_autre_mot_ferme_la_connexion() {
    for word in ["", "\n", "test\n", "Root\n", "rootx\n", " root\n", "root test\n", "root"] {
        let (mut tool, mut screen, mut client) = start();
        client.write_all(word.as_bytes()).unwrap();
        client.shutdown(Shutdown::Write).unwrap();

        let mut received = String::new();
        client.read_to_string(&mut received).unwrap();
        assert_eq!(received, "Bonjour eni\non sort\n", "mot envoyé : {word:?}");
        let mut displayed = String::new();
        screen.read_to_string(&mut displayed).unwrap();
        assert!(displayed.ends_with(&format!("{}\non sort\n", word.trim_end())), "{displayed}");
        assert!(tool.0.wait().unwrap().success());
    }
}

#[test]
fn n_ecoute_que_sur_la_machine_locale_par_defaut() {
    let mut tool = Tool(
        Command::new(env!("CARGO_BIN_EXE_exo10_remote_shell")).stdout(Stdio::piped()).spawn().unwrap(),
    );
    let mut line = String::new();
    BufReader::new(tool.0.stdout.take().unwrap()).read_line(&mut line).unwrap();
    assert_eq!(line, "En écoute sur 127.0.0.1:1338\n", "le port 1338 doit être libre");
}
