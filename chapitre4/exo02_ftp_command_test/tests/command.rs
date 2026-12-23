use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const BANNER: &[u8] = b"220-Serveur pr\xeat\r\n220-deux\r\n220-trois\r\n quatre\r\n220 cinq\r\n";

/// Serveur d'une session : envoie `banner`, puis une réponse par read(). Rend son adresse et les commandes reçues.
fn serve(banner: &'static [u8], replies: &'static [&'static str]) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let session = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        stream.write_all(banner).unwrap();
        let mut commands = Vec::new();
        for reply in replies {
            let mut buffer = [0; 1024];
            let size = stream.read(&mut buffer).unwrap_or(0);
            commands.push(String::from_utf8_lossy(&buffer[..size]).to_string());
            let _ = stream.write_all(reply.as_bytes());
        }
        commands
    });
    (address, session)
}

/// Lance l'outil. Échoue s'il n'a pas fini en 5 s.
fn run(address: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_exo02_ftp_command_test"))
        .args([address, "ftp", "s:cret"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    for _ in 0..500 {
        if child.try_wait().unwrap().is_some() {
            return child.wait_with_output().unwrap();
        }
        thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    panic!("l'outil ne rend pas la main");
}

/// Vérifie l'échec et rend le message d'erreur.
fn failure(output: &Output) -> String {
    let (stdout, stderr) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(!stdout.contains("complete"), "{stdout}");
    assert!(!stderr.is_empty() && !stderr.contains("s:cret"), "{stderr}");
    stderr.to_string()
}

#[test]
fn shows_every_reply_as_received() {
    let replies = &["331 mot de passe\r\n", "230 connecte\r\n", "257 \"/\"\r\n", "221 au revoir\r\n"];
    let (address, session) = serve(BANNER, replies);
    let output = run(&address);
    let expected = [BANNER, replies.concat().as_bytes(), b"FTP command test complete.\n"].concat();
    assert!(output.stdout == expected, "{}", String::from_utf8_lossy(&output.stdout));
    assert_eq!((output.status.code(), output.stderr.as_slice()), (Some(0), &b""[..]));
    assert_eq!(session.join().unwrap(), ["USER ftp\r\n", "PASS s:cret\r\n", "PWD\r\n", "QUIT\r\n"]);
}

#[test]
fn session_closed_in_the_middle_of_a_reply_is_an_error() {
    failure(&run(&serve(b"220-un\r\n220-de", &[]).0));
}

#[test]
fn refused_login_is_an_error() {
    let (address, session) = serve(BANNER, &["331 mot de passe\r\n", "530 Login incorrect\r\n", "257 \"/\"\r\n"]);
    assert!(failure(&run(&address)).contains("530 Login incorrect"));
    assert_eq!(session.join().unwrap(), ["USER ftp\r\n", "PASS s:cret\r\n", ""]);
}

#[test]
fn missing_server_is_an_error() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    failure(&run(&free.to_string()));
}

#[test]
fn reply_503_is_a_refusal_unless_user_opened_the_session() {
    let output = run(&serve(BANNER, &["230 connecte\r\n", "503 deja connecte\r\n", "257 \"/\"\r\n"]).0);
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    // FileZilla Server répond ainsi à un client sans TLS.
    let (address, session) = serve(BANNER, &["503 Use AUTH first.\r\n", ""]);
    assert!(failure(&run(&address)).contains("503 Use AUTH first."));
    assert_eq!(session.join().unwrap(), ["USER ftp\r\n", ""]);
    let (address, _) = serve(BANNER, &["331 mot de passe\r\n", "230 connecte\r\n", "503 PWD refuse\r\n"]);
    assert!(failure(&run(&address)).contains("503 PWD refuse"));
}
