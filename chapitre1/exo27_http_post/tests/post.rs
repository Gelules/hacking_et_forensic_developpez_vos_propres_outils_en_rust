use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread::JoinHandle;

const PAGE: &[u8] = b"<title>R\xe9sultat</title>\x00\xff";

/// Lance l'outil dans un dossier vide. L'adresse du livre est codée en dur : le faux serveur
/// se présente comme le proxy du système et rend la ligne de requête et le corps reçus.
fn post(name: &str, status: &'static str) -> (PathBuf, Output, JoinHandle<(String, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let proxy = format!("http://{}", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&client);
        let head: Vec<String> =
            reader.by_ref().lines().map(|line| line.unwrap().to_lowercase()).take_while(|line| !line.is_empty()).collect();
        let length = head.iter().find_map(|line| line.strip_prefix("content-length: ")).unwrap().parse().unwrap();
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        write!(client, "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n", PAGE.len()).unwrap();
        client.write_all(PAGE).unwrap();
        (head[0].clone(), String::from_utf8(body).unwrap())
    });
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_exo27_http_post"))
        .arg("µm python socket")
        .current_dir(&dir)
        .env_clear()
        .env("ALL_PROXY", proxy)
        .output()
        .unwrap();
    (dir, out, server)
}

#[test]
fn envoie_la_requete_et_enregistre_la_reponse() {
    let (dir, out, server) = post("exo27_reponse", "200 OK");
    let saved = std::fs::read(dir.join("resultat.html"));
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(saved.unwrap(), PAGE);
    let (request, body) = server.join().unwrap();
    assert_eq!(request, "post http://fr.search.yahoo.com/search http/1.1");
    assert_eq!(body, "p=%C2%B5m+python+socket");
}

#[test]
fn n_enregistre_pas_une_erreur_http() {
    let (dir, out, _) = post("exo27_erreur", "500 Internal Server Error");
    let saved = dir.join("resultat.html").exists();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!out.status.success());
    assert!(!saved);
    assert!(String::from_utf8_lossy(&out.stderr).contains("Status(500"));
}
