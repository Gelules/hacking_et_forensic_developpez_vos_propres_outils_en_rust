use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const BANNER: &[u8] = b"220 pret\r\n";

enum Reaction {
    Reply(&'static str),
    /// La session se ferme sans réponse, le serveur continue.
    Close,
    /// La session reste ouverte sans réponse, le serveur continue.
    Silence,
    /// Le serveur répond, puis s'arrête.
    ReplyAndDie(&'static str),
}
use Reaction::*;

/// Serveur qui traite chaque read() comme une commande. Rend son adresse et les commandes reçues.
fn serve(
    banner: &'static [u8],
    mut react: impl FnMut(&str) -> Reaction + Send + 'static,
) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let commands = Arc::new(Mutex::new(Vec::new()));
    let received = commands.clone();
    thread::spawn(move || {
        let mut silent = Vec::new();
        'sessions: for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            stream.write_all(banner).unwrap();
            let mut buffer = [0; 4096];
            loop {
                let size = stream.read(&mut buffer).unwrap_or(0);
                if size == 0 {
                    continue 'sessions;
                }
                let command = String::from_utf8_lossy(&buffer[..size]).to_string();
                let reaction = react(&command);
                received.lock().unwrap().push(command);
                // Une écriture peut échouer si le client est déjà parti : la session suivante continue.
                match reaction {
                    Reply(reply) => drop(stream.write_all(format!("{reply}\r\n").as_bytes())),
                    Close => continue 'sessions,
                    Silence => {
                        silent.push(stream);
                        continue 'sessions;
                    }
                    ReplyAndDie(reply) => return drop(stream.write_all(format!("{reply}\r\n").as_bytes())),
                }
            }
        }
    });
    (address, commands)
}

fn healthy(command: &str) -> Reaction {
    match command.split(' ').next().unwrap() {
        "USER" => Reply("331 mot de passe"),
        "PASS" => Reply("230 connecte"),
        "QUIT\r\n" => Reply("221 au revoir"),
        "MKD" | "CWD" | "STOR" => Reply("550 refuse"),
        _ => Reply("500 commande inconnue"),
    }
}

/// Vrai si `command` est `name` avec un argument d'au moins `size` octets, CRLF non compris.
fn reaches(command: &str, name: &str, size: usize) -> bool {
    command.starts_with(&format!("{name} ")) && command.len() >= name.len() + 1 + size + 2
}

/// Lance l'outil : code de sortie, stdout et stderr. Échoue s'il n'a pas fini en 10 s.
fn fuzz(address: &str) -> (Option<i32>, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tp3_ftp_fuzzer"))
        .arg(address)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut finished = false;
    for _ in 0..1000 {
        finished = child.try_wait().unwrap().is_some();
        if finished {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    if !finished {
        child.kill().unwrap();
    }
    let output = child.wait_with_output().unwrap();
    let (stdout, stderr) = (String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap());
    assert!(finished, "l'outil ne rend pas la main, fin de sa sortie : {:?}", stdout.lines().last());
    (output.status.code(), stdout, stderr)
}

#[test]
fn sends_the_commands_of_the_book_one_write_each() {
    let (address, commands) = serve(BANNER, healthy);
    let (code, stdout, stderr) = fuzz(&address);
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
    assert!(!stdout.contains("Crash") && stdout.contains("pas de crash"), "{stdout}");
    // chap1_tp3.py : car = " " puis 20 « A » de plus à chaque tour, tant que len(car) < 2000.
    let mut expected = Vec::new();
    for name in ["MKD", "CWD", "STOR"] {
        for n in (20..=2000).step_by(20) {
            let payload = format!("{name}  {}\r\n", "A".repeat(n));
            expected.extend(["USER ftp\r\n", "PASS ftp\r\n", &payload, "QUIT\r\n"].map(String::from));
        }
    }
    let commands = commands.lock().unwrap();
    assert!(commands.starts_with(&expected), "{} commandes reçues, {} attendues", commands.len(), expected.len());
}

#[test]
fn reports_the_payload_that_closes_the_session() {
    // 1041 : la taille qui fait tomber Ability Server p. 174.
    let react = |command: &str| if reaches(command, "STOR", 1041) { Close } else { healthy(command) };
    let (code, stdout, _) = fuzz(&serve(BANNER, react).0);
    assert_eq!(code, Some(0));
    assert_eq!(stdout.matches("Crash").count(), 1, "{stdout}");
    assert!(stdout.lines().last().unwrap().contains("STOR avec 1041 octets"), "{stdout}");
}

#[test]
fn reports_the_payload_left_without_an_answer() {
    let react = |command: &str| if reaches(command, "CWD", 1000) { Silence } else { healthy(command) };
    let (_, stdout, _) = fuzz(&serve(BANNER, react).0);
    let last = stdout.lines().last().unwrap();
    assert!(last.contains("Crash") && last.contains("CWD avec 1001 octets"), "{last}");
}

#[test]
fn blames_the_last_payload_sent_when_the_server_answers_then_dies() {
    let react = |command: &str| if reaches(command, "MKD", 2001) { ReplyAndDie("550 refuse") } else { healthy(command) };
    let (_, stdout, _) = fuzz(&serve(BANNER, react).0);
    let last = stdout.lines().last().unwrap();
    assert!(last.contains("Crash") && last.contains("MKD avec 2001 octets"), "{last}");
}

#[test]
fn sees_that_the_very_last_payload_killed_the_server() {
    let react = |command: &str| if reaches(command, "STOR", 2001) { ReplyAndDie("550 refuse") } else { healthy(command) };
    let (_, stdout, _) = fuzz(&serve(BANNER, react).0);
    let last = stdout.lines().last().unwrap();
    assert!(last.contains("Crash") && last.contains("STOR avec 2001 octets"), "{last}");
}

#[test]
fn waits_for_the_end_of_a_session_before_the_next_payload() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        for reply in ["220 pret", "331 mot de passe", "230 connecte", "550 refuse"] {
            stream.write_all(format!("{reply}\r\n").as_bytes()).unwrap();
            let _ = stream.read(&mut [0; 4096]).unwrap();
        }
        // Le serveur met 200 ms à tomber après QUIT : aucune session ne doit s'ouvrir entre-temps.
        thread::sleep(Duration::from_millis(200));
        listener.set_nonblocking(true).unwrap();
        listener.accept().is_err()
    });
    let (_, stdout, _) = fuzz(&address);
    // Avant join(), qui attendrait sans fin un outil arrêté sans s'être connecté.
    assert!(stdout.contains("Crash potentiel: MKD avec 21 octets"), "{stdout}");
    assert!(server.join().unwrap(), "session ouverte avant la fin de la précédente");
}

#[test]
fn reads_a_whole_latin1_banner_before_sending() {
    let react = |command: &str| if reaches(command, "STOR", 1000) { Close } else { healthy(command) };
    let (address, commands) = serve(b"220-Serveur pr\xeat\r\n220-deux\r\n220-trois\r\n quatre\r\n220 cinq\r\n", react);
    let (_, stdout, _) = fuzz(&address);
    assert!(stdout.lines().last().unwrap().contains("STOR avec 1001 octets"), "{stdout}");
    assert!(stdout.contains(" 21 octets: 550 refuse"), "{stdout}");
    assert_eq!(commands.lock().unwrap().iter().filter(|c| c.contains("AAA")).count(), 100 + 100 + 50);
}

#[test]
fn refused_login_is_an_error_and_not_a_crash() {
    let mut logins = 0;
    let react = move |command: &str| {
        logins += command.starts_with("PASS") as u32;
        if logins == 3 { Reply("530 Login incorrect") } else { healthy(command) }
    };
    let (code, stdout, stderr) = fuzz(&serve(BANNER, react).0);
    assert_eq!(code, Some(1));
    assert_eq!(stdout, "MKD avec 21 octets: 550 refuse\nMKD avec 41 octets: 550 refuse\n");
    assert!(stderr.contains("530 Login incorrect") && stderr.contains("MKD avec 41 octets"), "{stderr}");
}

#[test]
fn missing_server_is_an_error_and_not_a_crash() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let (code, stdout, stderr) = fuzz(&free.to_string());
    assert_eq!((code, stdout.as_str()), (Some(1), ""));
    assert!(!stderr.is_empty() && !stderr.contains("panicked"), "{stderr}");
}

#[test]
fn reply_503_is_a_refusal_unless_user_opened_the_session() {
    let react = |command: &str| match command {
        "USER ftp\r\n" => Reply("230 connecte"),
        "PASS ftp\r\n" => Reply("503 deja connecte"),
        _ => healthy(command),
    };
    let (code, stdout, stderr) = fuzz(&serve(BANNER, react).0);
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
    assert!(stdout.ends_with("pas de crash détecté\n"), "{stdout}");
    // FileZilla Server répond ainsi à un client sans TLS.
    let react = |command: &str| if command == "USER ftp\r\n" { Reply("503 Use AUTH first.") } else { healthy(command) };
    let (code, _, stderr) = fuzz(&serve(BANNER, react).0);
    assert!(code == Some(1) && stderr.contains("503 Use AUTH first."), "{stderr}");
}
