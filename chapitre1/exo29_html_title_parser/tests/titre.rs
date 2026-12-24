use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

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
    // Jeux qui ne peuvent pas être le sien : l'UTF-16, et un ancien dont encoding_rs ferait un seul « \u{FFFD} »
    assert_eq!(title_of_file("exo29_utf16.html", b"<meta charset=utf-16><title>\xe9t\xe9</title>"), "Titre: été\n");
    let head = "200 OK\r\nContent-Type: text/html; charset=hz-gb-2312";
    assert_eq!(title_of_url(head, b"<title>\xe9t\xe9</title>"), "Titre: été\n");
    // Marque UTF-8 (BOM) d'un fragment inclus en tête
    assert_eq!(title_of_file("exo29_bom.html", &[b"\xef\xbb\xbf", LATIN1].concat()), "Titre: L’été\n");
    // Par hasard de l'UTF-8 valide : « É» », « Å“ » (œ), « Å’ » (Œ), et « â », espace insécable, « » » (du braille)
    for text in [&b"\xabLIBERT\xc9\xbb"[..], b"\x84\xc5\x93", b"S\xc5\x92N", b"\xab\xa0An-Nis\xe2\xa0\xbb"] {
        let page = [b"<title>\xc9t\xe9</title>", text].concat();
        assert_eq!(title_of_file("exo29_fortuit.html", &page), "Titre: Été\n", "{}", text.escape_ascii());
    }
    // « É» » dans le titre même : « ɻ » n'est pas un caractère vraisemblable
    let page = b"<title>ACTUALIT\xc9 \xabLIBERT\xc9\xbb</title>";
    assert_eq!(title_of_file("exo29_fortuit.html", page), "Titre: ACTUALITÉ «LIBERTÉ»\n");
}

#[test]
fn des_octets_faux_ne_gatent_pas_une_page_utf8() {
    // Description coupée au milieu d'un caractère
    let page = b"<meta charset=utf-8><meta name=description content='coup\xc3'><title>L\xe2\x80\x99an</title>";
    assert_eq!(title_of_file("exo29_coupe.html", page), "Titre: L’an\n");
    // Commentaires des lecteurs en latin-1
    for title in ["ÉTAT", "Bob’s Diner – Menu", "Cœur", "Promo 🎉", "Новости"] {
        let page = [format!("<title>{title}</title>").as_bytes(), b"\xe9 \xe9 \xe9"].concat();
        assert_eq!(title_of_file("exo29_mixte.html", &page), format!("Titre: {title}\n"));
    }
    // U+FFFD écrit tel quel dans une page valide
    let page = "<title>caf\u{FFFD}</title>".as_bytes();
    assert_eq!(title_of_file("exo29_remplace.html", page), "Titre: caf\u{FFFD}\n");
}

#[test]
fn suit_le_jeu_de_caracteres_annonce() {
    // En KOI8-R, « её » est aussi de l'UTF-8 valide
    let page = b"<title>\xc5\xa3</title>";
    assert_eq!(title_of_url("200 OK\r\nContent-Type: text/html; charset=koi8-r", page), "Titre: её\n");
    // Le script est en UTF-8, pas la page
    let page = b"<script charset=utf-8></script><meta http-equiv=Content-Type content='text/html; Charset=\"KOI8-R\"'><title>\xf0\xd2\xc9\xd7\xc5\xd4</title>";
    assert_eq!(title_of_file("exo29_koi8.html", page), "Titre: Привет\n");
    // Même avec un commentaire en UTF-8 plus long que la page ; l'ISO-2022-JP n'a que des octets ASCII
    for (charset, title) in [("iso-2022-jp", &b"\x1b$BF|K\\8l\x1b(B"[..]), ("euc-jp", b"\xc6\xfc\xcb\xdc\xb8\xec")] {
        for comment in ["", "ありがとうございました"] {
            let head = format!("<meta charset={charset}><title>");
            let page = [head.as_bytes(), title, b"</title>", comment.as_bytes()].concat();
            assert_eq!(title_of_file("exo29_japonais.html", &page), "Titre: 日本語\n", "{charset} {comment}");
        }
    }
    // Annoncé par l'en-tête
    for (head, page) in [
        ("200 OK\r\nContent-Type: text/html; charset=iso-2022-jp", &b"<title>\x1b$BF|K\\8l\x1b(B</title>\xe3\x81\x82"[..]),
        ("200 OK\r\nContent-Type: text/html; charset=euc-jp", b"<title>\xc6\xfc\xcb\xdc\xb8\xec</title>\xe3\x81\x82"),
    ] {
        assert_eq!(title_of_url(head, page), "Titre: 日本語\n", "{head}");
    }
}

#[test]
fn reconnait_une_page_utf8_mal_annoncee() {
    for (head, title) in [
        ("<script charset=iso-8859-1></script><meta charset=utf-8>", "été"),
        ("<meta charset=iso-8859-1>", "été"),
        // Couleurs d'un terminal, dont l'octet ESC sert aussi à l'ISO-2022-JP
        ("<meta charset=iso-8859-1><!--\x1b[0m-->", "été"),
        ("<meta charset=iso-2022-jp>", "été"),
        ("<meta charset=utf-16>", "ete"),
    ] {
        let page = format!("{head}<title>{title}</title>");
        assert_eq!(title_of_file("exo29_utf8.html", page.as_bytes()), format!("Titre: {title}\n"), "{head}");
    }
    // En-tête resté en Big5, où la page a des fautes
    let page = "<title>台北咖啡館</title>".as_bytes();
    assert_eq!(title_of_url("200 OK\r\nContent-Type: text/html; charset=Big5", page), "Titre: 台北咖啡館\n");
}

#[test]
fn signale_un_fichier_absent_une_erreur_http_et_une_page_compressee() {
    for source in [
        "absent.html".to_string(),
        serve("404 Not Found", b"<title>Introuvable</title>"),
        serve("200 OK\r\nContent-Encoding: gzip", b"\x1f\x8b\x08"),
    ] {
        let out = run(source);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}

#[test]
#[ignore = "dure 30 s"]
fn signale_un_serveur_muet() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let mut client = listener.accept().unwrap().0;
        client.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
        // Lit la requête, puis attend que l'outil raccroche
        std::io::copy(&mut client, &mut std::io::sink())
    });
    let out = run(url);
    server.join().unwrap().expect("l'outil attend encore après 40 s");
    assert_eq!(out.status.code(), Some(1));
}
