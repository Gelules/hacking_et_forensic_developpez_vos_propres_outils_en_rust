use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::{env, fs, process, thread};

const OK: &str = "220 test\r\n250 ok\r\n250 ok\r\n250 ok\r\n354 go\r\n250 ok\r\n221 fin\r\n";

/// Choisit un mode, donne l'adresse d'un faux serveur SMTP qui envoie d'avance toutes ses
/// réponses, puis tape une réponse par ligne.
/// Rend la sortie de l'outil et ce que le serveur a reçu.
fn answer(replies: &'static str, mode: &str, answers: &[u8]) -> (Output, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        client.write_all(replies.as_bytes()).unwrap();
        let mut received = String::new();
        client.read_to_string(&mut received).ok();
        received
    });
    let mut tool = Command::new(env!("CARGO_BIN_EXE_tp2_mailer"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let text = format!("{mode}\n{addr}\na@b.fr\nc@d.fr\nsujet\n");
    tool.stdin.take().unwrap().write_all(&[text.as_bytes(), answers, b"\n"].concat()).ok();
    let out = tool.wait_with_output().unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(addr).ok();
    (out, received.join().unwrap())
}

fn file(name: &str, content: &[u8]) -> PathBuf {
    let path = env::temp_dir().join(format!("tp2_{}_{name}", process::id()));
    fs::write(&path, content).unwrap();
    path
}

fn assert_received((out, received): &(Output, String), expected: &[&str]) {
    assert!(out.status.success(), "{out:?}");
    for text in expected {
        assert!(received.contains(text), "{text} absent de {received}");
    }
}

#[test]
fn plain_mail_keeps_the_chosen_date_and_the_accents() {
    // tapés en UTF-8, puis en Latin-1
    for message in ["Votre reçu est joint.".as_bytes(), b"Votre re\xe7u est joint."] {
        let result = answer(OK, "1", &[b"Thu, 27 Oct 2011 11:22:51 +0100\n", message].concat());
        let expected = [
            "MAIL FROM:<a@b.fr>\r\nRCPT TO:<c@d.fr>\r\n",
            "\r\nDate: Thu, 27 Oct 2011 11:22:51 +0100\r\n",
            "\r\nMessage-ID: <",
            "\r\nContent-Type: text/plain; charset=utf-8\r\n",
            "\r\n\r\nVotre re=C3=A7u est joint.\r\n",
        ];
        assert_received(&result, &expected);
    }
}

#[test]
fn html_page_comes_from_a_file_and_keeps_its_bytes() {
    let page = file("latin1.html", b"<meta charset=latin1>\xe9t\xe9");
    let result = answer(OK, "2", format!("\n{}", page.display()).as_bytes());
    fs::remove_file(page).unwrap();
    // sans réponse, la date est celle de l'envoi
    let expected = [" +0000\r\n", "\r\nContent-Type: text/html\r\n", "\r\n\r\nPG1ldGEgY2hhcnNldD1sYXRpbjE+6XTp"];
    assert_received(&result, &expected);
}

#[test]
fn attachment_is_named_without_its_directory() {
    let page = file("page.html", "<b>été</b>\n<i>fin</i>\n".as_bytes());
    let joined = file("joint.bin", b"\0\xff");
    let result = answer(OK, "3", format!("\n{}\n{}", page.display(), joined.display()).as_bytes());
    fs::remove_file(&page).unwrap();
    fs::remove_file(&joined).unwrap();
    let name = joined.file_name().unwrap().to_str().unwrap();
    let expected = [
        "\r\nContent-Type: text/html; charset=utf-8\r\n",
        "\r\n\r\n<b>=C3=A9t=C3=A9</b>\r\n<i>fin</i>\r\n",
        &format!("\r\nContent-Disposition: attachment; filename=\"{name}\"\r\n"),
        "\r\n\r\nAP8=\r\n",
    ];
    assert_received(&result, &expected);
}

#[test]
fn refused_recipient_is_a_failure() {
    let (out, _) = answer("220 test\r\n250 ok\r\n250 ok\r\n550 inconnu\r\n221 fin\r\n", "1", b"\nx");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("550"), "{out:?}");
}

#[test]
fn mode_4_is_refused_before_any_question() {
    let (out, _) = answer("", "4", b"");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("Serveur"), "{out:?}");
}
