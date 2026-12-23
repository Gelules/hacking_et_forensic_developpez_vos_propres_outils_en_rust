use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};

fn run(source: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo31_html_charref_parser")).arg(source).env_clear().output().unwrap()
}

#[test]
fn decode_les_references_du_fichier_du_livre() {
    let page = "<HTML>\n<HEAD>\n<TITLE> Titre du Document &amp; Introduction &#174;</TITLE>\n</HEAD>\n<BODY>\nVoici le corps du texte\n</BODY>\n</HTML>\n";
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exo31_livre.html");
    std::fs::write(&path, page).unwrap();
    let out = run(path.to_str().unwrap());
    std::fs::remove_file(&path).unwrap();
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Titre (avec références de caractères décodées):  Titre du Document & Introduction ®\n"
    );
}

#[test]
fn garde_les_accents_d_une_page_latin1_servie_en_http() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        BufReader::new(&client).lines().find(|line| line.as_ref().unwrap().is_empty());
        let page = b"<meta charset=iso-8859-1><title>\xe9t\xe9 &#233;&#xe9;</title>";
        write!(client, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n", page.len()).unwrap();
        client.write_all(page).unwrap();
    });
    let out = run(&url);
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "Titre (avec références de caractères décodées): été éé\n");
}

#[test]
fn signale_un_fichier_absent() {
    let out = run("absent.html");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("NotFound"));
}
