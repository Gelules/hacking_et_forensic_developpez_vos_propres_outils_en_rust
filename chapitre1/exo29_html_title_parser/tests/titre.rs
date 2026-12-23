use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};

const LATIN1: &[u8] = b"<html><head><meta charset=\"iso-8859-1\"><title>L\x92\xe9t\xe9</title></head></html>";

fn run(source: impl AsRef<OsStr>) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo29_html_title_parser")).arg(source).env_clear().output().unwrap()
}

fn title_of_file(name: impl AsRef<Path>, page: &[u8]) -> String {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, page).unwrap();
    let out = run(&path);
    std::fs::remove_file(&path).unwrap();
    String::from_utf8(out.stdout).unwrap()
}

/// Sert `page` une seule fois et rend son URL.
fn serve(head: &'static str, page: &'static [u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        BufReader::new(&client).lines().find(|line| line.as_ref().unwrap().is_empty());
        write!(client, "HTTP/1.1 {head}\r\nContent-Length: {}\r\n\r\n", page.len()).unwrap();
        client.write_all(page).unwrap();
    });
    url
}

fn title_of_url(content_type: &'static str, page: &'static [u8]) -> String {
    String::from_utf8(run(serve(content_type, page)).stdout).unwrap()
}

#[test]
fn lit_le_fichier_du_livre() {
    let page = "<HTML>\n<HEAD>\n<TITLE> Titre du Document </TITLE>\n</HEAD>\n<BODY>\nVoici le corps du texte\n</BODY>\n</HTML>\n";
    assert_eq!(title_of_file("exo29_livre.html", page.as_bytes()), "Titre:  Titre du Document \n");
}

#[test]
#[cfg(target_os = "linux")]
fn lit_un_fichier_au_nom_latin1() {
    use std::os::unix::ffi::OsStrExt;
    let name = OsStr::from_bytes(b"exo29_\xe9t\xe9.html");
    assert_eq!(title_of_file(name, b"<title>titre</title>"), "Titre: titre\n");
}

#[test]
fn garde_les_accents_d_une_page_latin1() {
    assert_eq!(title_of_file("exo29_latin1.html", LATIN1), "Titre: L’été\n");
    assert_eq!(title_of_url("200 OK\r\nContent-Type: text/html", LATIN1), "Titre: L’été\n");
    // Serveur qui annonce de l'UTF-8 pour toutes ses pages
    assert_eq!(title_of_url("200 OK\r\nContent-Type: text/html; charset=UTF-8", LATIN1), "Titre: L’été\n");
}

#[test]
fn un_octet_faux_ne_gate_pas_une_page_utf8() {
    let page = b"<meta charset=utf-8><meta name=description content='coup\xc3'><title>\xc3\x89t\xc3\xa9</title>";
    assert_eq!(title_of_file("exo29_coupe.html", page), "Titre: Été\n");
}

#[test]
fn suit_le_jeu_de_caracteres_annonce() {
    // En KOI8-R, « её » est aussi de l'UTF-8 valide
    let page = b"<title>\xc5\xa3</title>";
    assert_eq!(title_of_url("200 OK\r\nContent-Type: text/html; charset=koi8-r", page), "Titre: её\n");
    // Le script est en UTF-8, pas la page
    let page = b"<script charset=utf-8></script><meta http-equiv=Content-Type content='text/html; Charset=\"KOI8-R\"'><title>\xf0\xd2\xc9\xd7\xc5\xd4</title>";
    assert_eq!(title_of_file("exo29_koi8.html", page), "Titre: Привет\n");
    // L'ISO-2022-JP n'a que des octets ASCII
    let page = b"<meta charset=iso-2022-jp><title>\x1b$BF|K\\8l\x1b(B</title>";
    assert_eq!(title_of_file("exo29_iso2022.html", page), "Titre: 日本語\n");
}

#[test]
fn reconnait_une_page_utf8_mal_annoncee() {
    for (head, title) in [
        ("<script charset=iso-8859-1></script><meta charset=utf-8>", "été"),
        ("<meta charset=iso-8859-1>", "été"),
        ("<meta charset=utf-16>", "ete"),
    ] {
        let page = format!("{head}<title>{title}</title>");
        assert_eq!(title_of_file("exo29_utf8.html", page.as_bytes()), format!("Titre: {title}\n"), "{head}");
    }
}

#[test]
fn signale_un_fichier_absent_et_une_erreur_http() {
    for source in ["absent.html".to_string(), serve("404 Not Found", b"<title>Introuvable</title>")] {
        let out = run(source);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}
