use super::run;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const MINUTE: Duration = Duration::from_secs(60);
/// Fin de transfert que le serveur n'envoie qu'au bout de 2 s.
const TOO_LATE: &str = "226 trop tard";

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
                "NLST" => {
                    client.get_mut().write_all(b"150 liste\r\n").unwrap();
                    let names = b"welcome.msg\r\n\xe9t\xe9.txt\r\npub\tvieux\r\npub\r\n avec espaces \r\n";
                    passive.accept().unwrap().0.write_all(names).unwrap();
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

#[test]
fn counts_and_sorts_the_names_without_changing_them() {
    for ip in ["127.0.0.1", "::1"] {
        let (address, server) = serve(ip, "226 fini");
        let mut out = Vec::new();
        run(&address, MINUTE, &mut out).unwrap();
        let expected = b"5 entr\xc3\xa9es:\n avec espaces \npub\npub\tvieux\nwelcome.msg\n\xe9t\xe9.txt\n";
        assert!(out == expected, "{}", out.escape_ascii());
        assert_eq!(server.join().unwrap()[1], "PASS anonymous@");
    }
}

#[test]
fn aborted_listing_is_an_error_and_shows_nothing() {
    let (address, _server) = serve("127.0.0.1", "426 transfert interrompu");
    let mut out = Vec::new();
    assert!(run(&address, MINUTE, &mut out).unwrap_err().to_string().contains("426"));
    assert!(out.is_empty(), "{}", out.escape_ascii());
}

#[test]
fn server_that_stays_silent_is_an_error() {
    let (address, _server) = serve("127.0.0.1", TOO_LATE);
    assert!(run(&address, Duration::from_millis(200), &mut Vec::new()).is_err());
}
