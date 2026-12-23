use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};

fn run(source: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo31b_html_links")).arg(source).env_clear().output().unwrap()
}

#[test]
fn liste_les_liens_d_un_fichier() {
    let page = "<a href=\"/a\">un</a> <a name=\"x\">ancre</a> <a href=\"b.html?c=1&amp;d=2\"><b>de</b>ux</a>";
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exo31b_liens.html");
    std::fs::write(&path, page).unwrap();
    let out = run(path.to_str().unwrap());
    std::fs::remove_file(&path).unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "Liens trouvés:\n  un -> /a\n  deux -> b.html?c=1&d=2\n");
}

#[test]
fn garde_les_accents_d_une_page_latin1_servie_en_http() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        BufReader::new(&client).lines().find(|line| line.as_ref().unwrap().is_empty());
        let page = b"<meta charset=iso-8859-1><a href=\"/\xe9t\xe9\">\xc9t\xe9</a>";
        write!(client, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n", page.len()).unwrap();
        client.write_all(page).unwrap();
    });
    let out = run(&url);
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "Liens trouvés:\n  Été -> /été\n");
}

#[test]
fn signale_un_fichier_absent() {
    let out = run("absent.html");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("NotFound"));
}
