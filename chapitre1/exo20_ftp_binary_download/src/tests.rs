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

/// 5000 octets qui couvrent toutes les valeurs, CR et LF compris.
fn remote() -> Vec<u8> {
    (0..5000).map(|i| (i % 256) as u8).collect()
}

/// Serveur d'une seule session, qui répond `size` à SIZE et finit le transfert par `ending`. Rend les commandes reçues.
/// Il écoute en IPv4 si la machine n'a pas l'adresse `ip`.
fn serve(ip: &'static str, size: &'static str, ending: &'static str) -> (String, JoinHandle<Vec<String>>) {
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
                "SIZE" => size.to_string(),
                "RETR" => {
                    client.get_mut().write_all(b"150 envoi\r\n").unwrap();
                    passive.accept().unwrap().0.write_all(&remote()).unwrap();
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
    std::env::temp_dir().join(format!("exo20-{}-{name}", std::process::id()))
}

#[test]
fn shows_the_progress_of_an_identical_copy() {
    let (address, server) = serve("127.0.0.1", "213 5000", "226 fini");
    let local = local_file("ipv4");
    let mut out = Vec::new();
    let result = run(&address, MINUTE, &local, &mut out);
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
    assert_eq!(
        server.join().unwrap(),
        ["USER anonymous", "PASS anonymous@", "TYPE I", "SIZE welcome.msg", "PASV", "RETR welcome.msg", "QUIT"]
    );
}

#[test]
fn shows_no_total_when_the_size_is_unknown() {
    for (ip, size) in [("::1", "502 inconnu"), ("127.0.0.1", "213 0")] {
        let (address, _server) = serve(ip, size, "226 fini");
        let local = local_file("inconnue");
        let mut out = Vec::new();
        let result = run(&address, MINUTE, &local, &mut out);
        let written = fs::read(&local);
        let _ = fs::remove_file(&local);
        result.unwrap();
        assert_eq!(written.unwrap(), remote());
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("Réception de 5000 octets\n"), "{out}");
    }
}

#[test]
fn incomplete_transfer_is_an_error_and_leaves_no_file() {
    let cases = [
        ("213 5000", "426 transfert interrompu", "426 transfert interrompu"),
        ("213 5001", "226 fini", "5000 octets sur 5001"),
    ];
    for (size, ending, message) in cases {
        let (address, _server) = serve("127.0.0.1", size, ending);
        let local = local_file("incomplet");
        let result = run(&address, MINUTE, &local, &mut Vec::new());
        let written = fs::read(&local);
        let _ = fs::remove_file(&local);
        assert!(result.unwrap_err().to_string().contains(message));
        assert!(written.is_err());
    }
}

#[test]
fn server_that_stays_silent_is_an_error() {
    let (address, _server) = serve("127.0.0.1", "213 5000", TOO_LATE);
    let local = local_file("tard");
    let result = run(&address, Duration::from_millis(200), &local, &mut Vec::new());
    let _ = fs::remove_file(&local);
    assert!(result.is_err());
}
