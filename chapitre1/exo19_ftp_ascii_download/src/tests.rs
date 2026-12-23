use super::run;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const MINUTE: Duration = Duration::from_secs(60);
/// Fin de transfert que le serveur n'envoie qu'au bout de 2 s.
const TOO_LATE: &str = "226 trop tard";

const REMOTE: &[u8] = b"d\xe9j\xe0 vu\r\n\r\nseul LF\nCR \r au milieu\r\nsans fin";
const LOCAL: &[u8] = b"d\xe9j\xe0 vu\n\nseul LF\nCR \r au milieu\nsans fin\n";

/// Serveur d'une seule session, qui finit le transfert par `ending`. Rend les commandes reçues.
/// Il écoute en IPv4 si la machine n'a pas l'adresse `ip`.
fn serve(ip: &'static str, ending: &'static str) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind((ip, 0)).or_else(|_| TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let passive = TcpListener::bind((address.ip(), 0)).unwrap();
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
                // En IPv4 seulement. Comme derrière un NAT, rien n'écoute à l'adresse annoncée.
                "PASV" if address.is_ipv4() => format!("227 mode passif (127,0,0,2,{},{})", port >> 8, port & 255),
                "RETR" => {
                    client.get_mut().write_all(b"150 envoi\r\n").unwrap();
                    passive.accept().unwrap().0.write_all(REMOTE).unwrap();
                    if ending == TOO_LATE {
                        thread::sleep(Duration::from_secs(2));
                    }
                    ending.to_string()
                }
                "QUIT" => "221 au revoir".to_string(),
                _ => "200 ok".to_string(),
            };
            commands.push(command);
        }
    });
    (address.to_string(), server)
}

fn local_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("exo19-{}-{name}", std::process::id()))
}

#[test]
fn writes_the_file_line_by_line_like_retrlines() {
    let (address, server) = serve("127.0.0.1", "226 fini");
    let local = local_file("ipv4");
    let result = run(&address, MINUTE, &local);
    let written = fs::read(&local);
    let _ = fs::remove_file(&local);
    result.unwrap();
    assert_eq!(written.unwrap(), LOCAL);
    let commands = server.join().unwrap();
    assert_eq!(commands[..3], ["USER anonymous", "PASS anonymous@", "TYPE A N"]);
    assert_eq!(commands[4..], ["RETR welcome.msg", "QUIT"]);
}

#[test]
fn downloads_over_ipv6() {
    let (address, _server) = serve("::1", "226 fini");
    let local = local_file("ipv6");
    let result = run(&address, MINUTE, &local);
    let written = fs::read(&local);
    let _ = fs::remove_file(&local);
    result.unwrap();
    assert_eq!(written.unwrap(), LOCAL);
}

#[test]
fn aborted_transfer_is_an_error_and_leaves_no_file() {
    let (address, _server) = serve("127.0.0.1", "426 transfert interrompu");
    let local = local_file("426");
    let result = run(&address, MINUTE, &local);
    let written = fs::read(&local);
    let _ = fs::remove_file(&local);
    assert!(result.unwrap_err().to_string().contains("426"));
    assert!(written.is_err());
}

#[test]
fn server_that_stays_silent_is_an_error() {
    let (address, _server) = serve("127.0.0.1", TOO_LATE);
    let local = local_file("tard");
    let result = run(&address, Duration::from_millis(200), &local);
    let _ = fs::remove_file(&local);
    assert!(result.is_err());
}
