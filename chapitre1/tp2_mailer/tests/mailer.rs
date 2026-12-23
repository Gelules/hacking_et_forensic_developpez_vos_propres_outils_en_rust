use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::{env, fs, process};

/// Faux serveur SMTP : sert un client, refuse « refuse@… » et rend les lignes reçues.
fn server() -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let lines = BufReader::new(client.try_clone().unwrap()).lines();
        let (mut received, mut in_message) = (Vec::new(), false);
        client.write_all(b"220 test\r\n").unwrap();
        for line in lines.map_while(Result::ok) {
            let reply = match line.as_str() {
                "." if in_message => {
                    in_message = false;
                    "250 ok\r\n"
                }
                _ if in_message => "",
                "DATA" => {
                    in_message = true;
                    "354 go\r\n"
                }
                l if l.contains("<refuse@") => "550 inconnu\r\n",
                _ => "250 ok\r\n",
            };
            received.push(line);
            if client.write_all(reply.as_bytes()).is_err() {
                break;
            }
        }
        received
    });
    (addr, received)
}

/// Lance l'outil et tape une réponse par ligne.
fn answer(answers: &[&str]) -> Output {
    let mut tool = Command::new(env!("CARGO_BIN_EXE_tp2_mailer"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let text = answers.join("\n") + "\n";
    tool.stdin.take().unwrap().write_all(text.as_bytes()).ok();
    let out = tool.wait_with_output().unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    if let Some(server) = answers.get(1) {
        TcpStream::connect(server).ok();
    }
    out
}

fn file(name: &str, content: &[u8]) -> PathBuf {
    let path = env::temp_dir().join(format!("tp2_{}_{name}", process::id()));
    fs::write(&path, content).unwrap();
    path
}

fn assert_received(received: &[String], expected: &[&str]) {
    for line in expected {
        assert!(received.iter().any(|l| l == line), "{line} absent de {received:#?}");
    }
}

#[test]
fn plain_mail_keeps_the_chosen_date_and_the_accents() {
    let (addr, received) = server();
    let date = "Thu, 27 Oct 2011 11:22:51 +0100";
    let out = answer(&["1", &addr, "a@b.fr", "c@d.fr", "sujet", date, "Votre reçu est joint."]);
    assert!(out.status.success(), "{out:?}");
    let received = received.join().unwrap();
    assert_received(
        &received,
        &[
            "MAIL FROM:<a@b.fr>",
            "RCPT TO:<c@d.fr>",
            "Date: Thu, 27 Oct 2011 11:22:51 +0100",
            "Content-Type: text/plain; charset=utf-8",
            "Votre re=C3=A7u est joint.",
        ],
    );
    assert!(received.iter().any(|l| l.starts_with("Message-ID: <")), "{received:#?}");
}

#[test]
fn html_page_comes_from_a_file_and_keeps_its_bytes() {
    let page = file("latin1.html", b"<meta charset=latin1>\xe9t\xe9");
    let (addr, received) = server();
    let out = answer(&["2", &addr, "a@b.fr", "c@d.fr", "sujet", "", page.to_str().unwrap()]);
    fs::remove_file(page).unwrap();
    assert!(out.status.success(), "{out:?}");
    let received = received.join().unwrap();
    assert_received(&received, &["Content-Type: text/html", "PG1ldGEgY2hhcnNldD1sYXRpbjE+6XTp"]);
    // sans réponse, la date est celle de l'envoi
    assert!(received.iter().any(|l| l.starts_with("Date: ") && l.len() > 20), "{received:#?}");
}

#[test]
fn attachment_is_named_without_its_directory() {
    let page = file("page.html", "<b>été</b>\n<i>fin</i>\n".as_bytes());
    let joined = file("joint.bin", b"\0\xff");
    let name = joined.file_name().unwrap().to_str().unwrap();
    let (addr, received) = server();
    let out = answer(&[
        "3",
        &addr,
        "a@b.fr",
        "c@d.fr",
        "sujet",
        "",
        page.to_str().unwrap(),
        joined.to_str().unwrap(),
    ]);
    fs::remove_file(&page).unwrap();
    fs::remove_file(&joined).unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_received(
        &received.join().unwrap(),
        &[
            "Content-Type: text/html; charset=utf-8",
            "<b>=C3=A9t=C3=A9</b>",
            "<i>fin</i>",
            &format!("Content-Disposition: attachment; filename=\"{name}\""),
            "AP8=",
        ],
    );
}

#[test]
fn refused_recipient_is_a_failure() {
    let (addr, _received) = server();
    let out = answer(&["1", &addr, "a@b.fr", "refuse@d.fr", "sujet", "", "x"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("550"), "{out:?}");
}

#[test]
fn mode_4_is_refused_before_any_question() {
    let out = answer(&["4"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("Serveur"), "{out:?}");
}
