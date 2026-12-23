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
    /// Le serveur envoie ces octets, puis s'arrête.
    Die(&'static [u8]),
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
                    Die(reply) => return drop(stream.write_all(reply)),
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
fn fuzz(args: &[&str]) -> (Option<i32>, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_exo03_ftp_fuzzer"))
        .args(args)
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

/// Tailles et commandes accusées, dans l'ordre : « 1041 bytes for STOR ».
fn crashes(stdout: &str) -> Vec<&str> {
    stdout.lines().filter_map(|l| l.split_once("CRASH at ")?.1.split_once('!')).map(|(crash, _)| crash).collect()
}

#[test]
fn sends_the_commands_of_the_book_one_write_each() {
    let (address, commands) = serve(BANNER, healthy);
    let (code, stdout, stderr) = fuzz(&[&address]);
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
    assert!(crashes(&stdout).is_empty() && stdout.ends_with("Fuzzing complete.\n"), "{stdout}");
    // Script_final_ftp_fuzzing.py : car = " " puis 10 « A » de plus à chaque tour, tant que len(car) < 2000.
    let commands = commands.lock().unwrap();
    let mut received = commands.as_slice();
    for name in ["MKD", "CWD", "STOR"] {
        for n in (10..=2000).step_by(10) {
            let payload = format!("{name}  {}\r\n", "A".repeat(n));
            received = received.strip_prefix(&["USER ftp\r\n", "PASS ftp\r\n", &payload, "QUIT\r\n"].map(String::from)).unwrap();
        }
        // Une session sans charge suit chaque commande : le serveur répond-il encore ?
        received = received.strip_prefix(&["USER ftp\r\n", "PASS ftp\r\n"].map(String::from)).unwrap();
        received = received.strip_prefix(&["QUIT\r\n".to_string()]).unwrap_or(received);
    }
}

#[test]
fn reports_the_payload_that_closes_the_session_then_tries_the_next_command() {
    // 1041 : la taille qui fait tomber Ability Server p. 174.
    let react = |command: &str| {
        if reaches(command, "MKD", 500) || reaches(command, "STOR", 1041) { Close } else { healthy(command) }
    };
    let (code, stdout, _) = fuzz(&[&serve(BANNER, react).0]);
    assert_eq!(code, Some(0));
    assert_eq!(crashes(&stdout), ["501 bytes for MKD", "1041 bytes for STOR"]);
    assert!(stdout.contains("CWD with 2001 bytes: 550 refuse\n"), "{stdout}");
}

#[test]
fn reports_the_payload_left_without_an_answer() {
    let react = |command: &str| if reaches(command, "CWD", 1000) { Silence } else { healthy(command) };
    let (_, stdout, _) = fuzz(&[&serve(BANNER, react).0]);
    assert_eq!(crashes(&stdout), ["1001 bytes for CWD"]);
}

#[test]
fn blames_only_the_command_that_killed_the_server() {
    let react = |command: &str| if reaches(command, "MKD", 500) { Die(b"") } else { healthy(command) };
    let (_, stdout, _) = fuzz(&[&serve(BANNER, react).0]);
    let mut blamed = crashes(&stdout);
    blamed.dedup();
    assert_eq!(blamed, ["501 bytes for MKD"], "{stdout}");
}

#[test]
fn blames_the_last_payload_sent_when_the_server_answers_then_dies() {
    for name in ["MKD", "STOR"] {
        let react = move |command: &str| if reaches(command, name, 2001) { Die(b"550 refuse\r\n") } else { healthy(command) };
        let (_, stdout, _) = fuzz(&[&serve(BANNER, react).0]);
        assert_eq!(crashes(&stdout), [format!("2001 bytes for {name}")]);
    }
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
    let (_, stdout, _) = fuzz(&[&address]);
    // Avant join(), qui attendrait sans fin un outil arrêté sans s'être connecté.
    assert_eq!(crashes(&stdout), ["11 bytes for MKD"]);
    assert!(server.join().unwrap(), "session ouverte avant la fin de la précédente");
}

#[test]
fn reads_a_whole_latin1_banner_before_sending() {
    let react = |command: &str| if reaches(command, "STOR", 1000) { Close } else { healthy(command) };
    let (address, commands) = serve(b"220-Serveur pr\xeat\r\n220-deux\r\n220-trois\r\n quatre\r\n220 cinq\r\n", react);
    let (_, stdout, _) = fuzz(&[&address]);
    assert_eq!(crashes(&stdout), ["1001 bytes for STOR"]);
    assert!(stdout.contains("MKD with 11 bytes: 550 refuse"), "{stdout}");
    assert_eq!(commands.lock().unwrap().iter().filter(|c| c.contains("AAA")).count(), 200 + 200 + 100);
}

#[test]
fn refused_login_is_an_error_and_not_a_crash() {
    let mut logins = 0;
    let react = move |command: &str| {
        logins += (command == "PASS s:cret\r\n") as u32;
        if logins == 3 { Reply("530 Login incorrect") } else { healthy(command) }
    };
    let (address, commands) = serve(BANNER, react);
    let (code, stdout, stderr) = fuzz(&[&address, "eni", "s:cret"]);
    assert_eq!(code, Some(1));
    assert!(commands.lock().unwrap().starts_with(&["USER eni\r\n", "PASS s:cret\r\n"].map(String::from)));
    assert!(crashes(&stdout).is_empty(), "{stdout}");
    assert!(stderr.contains("530 Login incorrect") && stderr.contains("21 bytes for MKD"), "{stderr}");
}

#[test]
fn missing_server_is_an_error_and_not_a_crash() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let (code, stdout, stderr) = fuzz(&[&free.to_string(), "ftp", "ftp"]);
    assert_eq!(code, Some(1));
    assert!(crashes(&stdout).is_empty(), "{stdout}");
    assert!(!stderr.is_empty() && !stderr.contains("panicked"), "{stderr}");
}

#[test]
fn reply_503_is_a_refusal_unless_user_opened_the_session() {
    let react = |command: &str| match command {
        "USER ftp\r\n" => Reply("230 connecte"),
        "PASS ftp\r\n" => Reply("503 deja connecte"),
        _ => healthy(command),
    };
    let (code, stdout, stderr) = fuzz(&[&serve(BANNER, react).0]);
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
    assert!(stdout.ends_with("Fuzzing complete.\n"), "{stdout}");
    // FileZilla Server répond ainsi à un client sans TLS.
    let react = |command: &str| if command == "USER ftp\r\n" { Reply("503 Use AUTH first.") } else { healthy(command) };
    let (code, _, stderr) = fuzz(&[&serve(BANNER, react).0]);
    assert!(code == Some(1) && stderr.contains("503 Use AUTH first."), "{stderr}");
}
