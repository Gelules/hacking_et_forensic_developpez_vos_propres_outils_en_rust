use super::run;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// 5000 octets qui couvrent toutes les valeurs, CR et LF compris.
fn remote() -> Vec<u8> {
    (0..5000).map(|i| (i % 256) as u8).collect()
}

/// Serveur d'une seule session, qui encadre le transfert par `opening` et `ending`. Rend les commandes reçues.
fn serve(ip: &'static str, opening: &'static str, ending: &'static str) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind((ip, 0)).unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let server = thread::spawn(move || {
        let passive = TcpListener::bind((ip, 0)).unwrap();
        let port = passive.local_addr().unwrap().port();
        let mut client = BufReader::new(listener.accept().unwrap().0);
        let mut commands = Vec::new();
        let mut reply = "220 pret".to_string();
        loop {
            client.get_mut().write_all(format!("{reply}\r\n").as_bytes()).unwrap();
            let mut command = String::new();
            if client.read_line(&mut command).unwrap_or(0) == 0 {
                return commands;
            }
            let command = command.trim_end().to_string();
            reply = match command.split(' ').next().unwrap() {
                "USER" => "331 mot de passe".to_string(),
                "PASS" => "230 connecte".to_string(),
                "EPSV" => format!("229 mode passif (|||{port}|)"),
                // Comme busybox et vsftpd : pas d'adresse IPv4 à donner à un client IPv6.
                "PASV" if ip == "::1" => format!("227 mode passif (0,0,0,0,{},{})", port >> 8, port & 255),
                "PASV" => format!("227 mode passif (127,0,0,1,{},{})", port >> 8, port & 255),
                "RETR" => {
                    client.get_mut().write_all(format!("{opening}\r\n").as_bytes()).unwrap();
                    passive.accept().unwrap().0.write_all(&remote()).unwrap();
                    ending.to_string()
                }
                "QUIT" => "221 au revoir".to_string(),
                _ => "200 ok".to_string(),
            };
            commands.push(command);
        }
    });
    (address, server)
}

fn local_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("exo20-{}-{name}", std::process::id()))
}

#[test]
fn shows_the_progress_of_an_identical_copy() {
    let (address, server) = serve("127.0.0.1", "150 Opening BINARY mode data connection for welcome.msg (5000 bytes).", "226 fini");
    let local = local_file("ipv4");
    let mut out = Vec::new();
    let result = run(&address, &local, &mut out);
    let written = fs::read(&local);
    let _ = fs::remove_file(&local);
    result.unwrap();
    assert_eq!(written.unwrap(), remote());
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Réception de 2048 sur 5000 octets (41.0%)\n\
         Réception de 4096 sur 5000 octets (81.9%)\n\
         Réception de 5000 sur 5000 octets (100.0%)\n\
         Fichier téléchargé (5000 octets)\n"
    );
    let commands = server.join().unwrap();
    assert_eq!(commands[..3], ["USER anonymous", "PASS anonymous@", "TYPE I"]);
    assert_eq!(commands[4..], ["RETR welcome.msg", "QUIT"]);
}

#[test]
fn downloads_over_ipv6_without_an_announced_size() {
    let (address, _server) = serve("::1", "150 envoi", "226 fini");
    let local = local_file("ipv6");
    let mut out = Vec::new();
    let result = run(&address, &local, &mut out);
    let written = fs::read(&local);
    let _ = fs::remove_file(&local);
    result.unwrap();
    assert_eq!(written.unwrap(), remote());
    assert!(String::from_utf8(out).unwrap().contains("Réception de 5000 octets\n"));
}

#[test]
fn aborted_transfer_is_an_error_and_leaves_no_file() {
    let (address, _server) = serve("127.0.0.1", "150 envoi", "426 transfert interrompu");
    let local = local_file("426");
    let result = run(&address, &local, &mut Vec::new());
    let written = fs::read(&local);
    let _ = fs::remove_file(&local);
    assert!(result.unwrap_err().to_string().contains("426"));
    assert!(written.is_err());
}

#[test]
fn banner_cut_in_the_middle_is_an_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    thread::spawn(move || listener.accept().unwrap().0.write_all(b"220-Bienvenue\r\n"));
    let (done, result) = mpsc::channel();
    thread::spawn(move || done.send(run(&address, &local_file("220"), &mut Vec::new()).is_err()));
    assert_eq!(result.recv_timeout(Duration::from_secs(5)), Ok(true));
}
