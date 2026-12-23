use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::{Command, Output};
use std::thread;

/// Un faux mandataire local répond à la place du site : l'hôte de l'URL n'est ni résolu ni contacté.
fn lancer(url: &str, statut: &'static str, page: &'static str) -> Output {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let mandataire = format!("http://{}", ecoute.local_addr().unwrap());
    thread::spawn(move || {
        let (mut flux, _) = ecoute.accept().unwrap();
        BufReader::new(flux.try_clone().unwrap())
            .lines()
            .find(|ligne| ligne.as_ref().unwrap().is_empty());
        let taille = page.len();
        write!(
            flux,
            "HTTP/1.1 {statut}\r\nContent-Length: {taille}\r\nConnection: close\r\n\r\n{page}"
        )
        .unwrap();
    });
    Command::new(env!("CARGO_BIN_EXE_tp4_subdomain_parser"))
        .arg(url)
        // En majuscules : reqwest la préfère à http_proxy, que la machine peut définir.
        .env("HTTP_PROXY", mandataire)
        .env_remove("no_proxy")
        .env_remove("NO_PROXY")
        .output()
        .unwrap()
}

const PAGE: &str = r#"
<a href="http://www.icq.com/">accueil</a> <a href="http://ftp.icq.com/pub">ftp</a>
<a href="http://people.icq.com/a">a</a> <a href="HTTP://PEOPLE.ICQ.COM/b">b</a>
<a href="http://my_site.icq.com/">site</a> <script src="https://static.cdn.icq.com/app.js"></script>
<script>var api = "https:\/\/api.icq.com\/v1";</script> Voir aussi blog.icq.com.
<a href="https://www.facebook.com/sharer.php?u=http%3A%2F%2Fencode.icq.com%2Fnews">partager</a>
<a href="http://m.icq.com.br/">Brésil</a> <a href="http://x.icq.community/">autre</a> notreicq.com
<script>document.cookie = "a=1; domain=.icq.com"; document.cookie = "b=1; domain=.chat.icq.com";</script>
Certificat *.icq.com, suite sur...icq.com et...mail.icq.com -irc.icq.com <!--old.icq.com-->
"#;

const ATTENDU: &str = "Sous-domaines trouvés pour icq.com (hors www):
  api.icq.com
  blog.icq.com
  chat.icq.com
  ftp.icq.com
  irc.icq.com
  mail.icq.com
  my_site.icq.com
  old.icq.com
  people.icq.com
  static.cdn.icq.com
";

#[test]
fn sous_domaines_reels_et_eux_seuls() {
    for url in [
        "http://www.icq.com",
        "http://ICQ.com:8000/",
        "http://icq.com?x=1",
    ] {
        let sortie = lancer(url, "200 OK", PAGE);
        let texte = String::from_utf8_lossy(&sortie.stdout);
        assert_eq!(texte, ATTENDU, "{url}");
        assert_eq!(sortie.status.code(), Some(0), "{url}");
    }
}

#[test]
fn domaine_cherche() {
    let page = "http://news.bbc.co.uk/ http://www.amazon.co.uk/ http://ftp.www.com/ \
        http://FTP.CAFÉ.fr/ http://www.café.fr/";
    for (url, domaine, nom) in [
        ("http://bbc.co.uk/", "bbc.co.uk", "news.bbc.co.uk"),
        ("http://www.com/", "www.com", "ftp.www.com"),
        ("http://café.fr/", "xn--caf-dma.fr", "ftp.xn--caf-dma.fr"),
    ] {
        let sortie = lancer(url, "200 OK", page);
        let attendu = format!("Sous-domaines trouvés pour {domaine} (hors www):\n  {nom}\n");
        assert_eq!(String::from_utf8_lossy(&sortie.stdout), attendu);
    }
}

#[test]
fn page_d_erreur_http_signalee() {
    let sortie = lancer("http://www.icq.com", "403 Forbidden", "refus");
    assert!(sortie.stdout.is_empty());
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("403"));
    assert!(!sortie.status.success());
}
