use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::Duration;

/// Attend un message de chef@exemple.fr sur un faux serveur POP3 qui envoie d'avance toutes ses
/// réponses, puis coupe. L'outil est tué s'il n'a pas fini en 5 secondes.
fn run(replies: &'static [u8]) -> Output {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        client.write_all(replies).ok();
        client.shutdown(Shutdown::Write).ok();
        client.read_to_end(&mut Vec::new()).ok();
    });
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo39_pop3_monitor"))
        .args([&addr, "moi", "secret", "chef@exemple.fr"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    for _ in 0..500 {
        if tool.try_wait().unwrap().is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    tool.kill().ok();
    tool.wait_with_output().unwrap()
}

#[test]
fn alerts_on_the_sender_only() {
    // le serveur coupe sans répondre à QUIT
    let out = run(b"+OK pret\r\n+OK\r\n+OK\r\n+OK 4 300\r\n\
        +OK\r\nFrom: a@b.fr\r\nTo: chef@exemple.fr\r\n\r\nchef@exemple.fr\r\n . \r\nD\xe9j\xe0\r\n.\r\n\
        +OK\r\nFrom: Chef@Exemple.FR\r\n\r\nx\r\n.\r\n\
        +OK\r\nFrom: Ren\xe9 <rene@exemple.fr>\r\n\r\nx\r\n.\r\n\
        +OK\r\nFrom: =?utf-8?q?Le_chef_=C3=A0_Paris?=\r\n <chef@exemple.fr>\r\n\r\nx\r\n.\r\n");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "Nombre de mails: 4\nTaille totale: 300\n\
         Message URGENT de Chef@Exemple.FR\n\
         Message URGENT de Le chef à Paris <chef@exemple.fr>\n"
    );
}

#[test]
fn unreadable_headers_are_reported_and_the_next_message_is_checked() {
    let out = run(b"+OK pret\r\n+OK\r\n+OK\r\n+OK 2 60\r\n\
        +OK\r\n espace en tete\r\nFrom: a@b.fr\r\n\r\n.\r\n\
        +OK\r\nFrom: chef@exemple.fr\r\n\r\n.\r\n+OK\r\n");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("Message 1"), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("URGENT de chef@"), "{out:?}");
}

#[test]
fn refused_or_cut_replies_are_failures() {
    let cases: [(&[u8], &str); 4] = [
        (b"+OK pret\r\n+OK\r\n-ERR mot de passe refuse\r\n", "mot de passe refuse"),
        (b"+OK pret\r\n+OK\r\n+OK\r\n+OK bizarre\r\n", "bizarre"),
        (b"+OK pret\r\n+OK\r\n+OK\r\n+OK 1 9\r\n-ERR absent\r\n", "absent"),
        (b"+OK pret\r\n+OK\r\n+OK\r\n+OK 1 9\r\n+OK\r\nFrom: a@b.fr\r\nTo", "coupée"),
    ];
    for (replies, reason) in cases {
        let out = run(replies);
        assert_eq!(out.status.code(), Some(1), "{reason}: {out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(reason), "{reason}: {out:?}");
    }
}
