// Fuzzing HTTP (p. 200-201)
// Réimplémente les blocs de fuzzing Sulley du livre en Rust pur :
// verbes, chemins, en-têtes, POST, cookies.

use std::env;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// Chaînes de fuzzing classiques (équivalent des mutations Sulley).
const FUZZ_STRINGS: &[&str] = &[
    "",
    "A",
    "/%00/",
    "/%25%5c..%25%5c..%25%5c..%25%5c..%25%5c..%25%5c..%25%5c../",
    "/%2e%2e/%2e%2e/%2e%2e/%2e%2e/etc/passwd",
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    "\r\n\r\n",
    "\x00",
    "{{{}}}",
    "<script>alert(1)</script>",
    "' OR '1'='1",
    "..\\..\\..\\..\\..\\..\\..\\boot.ini",
];

fn fuzz_longueurs() -> Vec<String> {
    let mut v = Vec::new();
    for &n in &[1, 10, 100, 256, 512, 1024, 2048, 4096, 8192, 16384, 65535] {
        v.push("A".repeat(n));
    }
    v
}

fn envoyer(cible: &str, requete: &[u8]) -> io::Result<String> {
    let mut stream = TcpStream::connect(cible)?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.write_all(requete)?;
    let mut buf = vec![0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(n) => n,
        Err(e) if e.kind() == io::ErrorKind::TimedOut => 0,
        Err(e) => return Err(e),
    };
    Ok(String::from_utf8_lossy(&buf[..n]).to_string())
}

fn block_verbes(cible: &str, compteur: &mut usize) {
    let verbes = ["GET", "HEAD", "POST", "OPTIONS", "TRACE", "PUT", "DELETE", "PROPFIND"];
    let longueurs = fuzz_longueurs();
    let mutations: Vec<&str> = FUZZ_STRINGS.iter().copied().chain(longueurs.iter().map(|s| s.as_str())).collect();

    for verbe in &verbes {
        for mutation in &mutations {
            let requete = format!("{verbe} /{mutation} HTTP/1.1\r\nHost: fuzz\r\n\r\n");
            *compteur += 1;
            match envoyer(cible, requete.as_bytes()) {
                Ok(r) if r.is_empty() => println!("[{compteur}] {verbe} /{} → pas de réponse (crash ?)", abbrevier(mutation)),
                Ok(_) => {}
                Err(e) => println!("[{compteur}] {verbe} /{} → {e}", abbrevier(mutation)),
            }
        }
    }
}

fn block_headers(cible: &str, compteur: &mut usize) {
    let longueurs = fuzz_longueurs();
    let mutations: Vec<&str> = FUZZ_STRINGS.iter().copied().chain(longueurs.iter().map(|s| s.as_str())).collect();

    for mutation in &mutations {
        let requete = format!(
            "GET / HTTP/1.1\r\nHost: {mutation}\r\nUser-Agent: {mutation}\r\nAccept-Language: {mutation}\r\nKeep-Alive: {mutation}\r\nConnection: {mutation}\r\nReferer: {mutation}\r\n\r\n"
        );
        *compteur += 1;
        match envoyer(cible, requete.as_bytes()) {
            Ok(r) if r.is_empty() => println!("[{compteur}] HEADERS {mutation} → pas de réponse (crash ?)",
                mutation = abbrevier(mutation)),
            Ok(_) => {}
            Err(e) => println!("[{compteur}] HEADERS {} → {e}", abbrevier(mutation)),
        }
    }
}

fn block_post(cible: &str, compteur: &mut usize) {
    let longueurs = fuzz_longueurs();
    let mutations: Vec<&str> = FUZZ_STRINGS.iter().copied().chain(longueurs.iter().map(|s| s.as_str())).collect();

    for mutation in &mutations {
        let body = format!("{}={}", "A".repeat(100), mutation);
        let requete = format!(
            "POST / HTTP/1.1\r\nHost: fuzz\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        *compteur += 1;
        match envoyer(cible, requete.as_bytes()) {
            Ok(r) if r.is_empty() => println!("[{compteur}] POST body={} → pas de réponse (crash ?)", abbrevier(mutation)),
            Ok(_) => {}
            Err(e) => println!("[{compteur}] POST body={} → {e}", abbrevier(mutation)),
        }
    }
}

fn block_cookie(cible: &str, compteur: &mut usize) {
    let longueurs = fuzz_longueurs();
    let mutations: Vec<&str> = FUZZ_STRINGS.iter().copied().chain(longueurs.iter().map(|s| s.as_str())).collect();

    for mutation in &mutations {
        let requete = format!(
            "GET / HTTP/1.1\r\nHost: fuzz\r\nCookie: auth={mutation}\r\n\r\n"
        );
        *compteur += 1;
        match envoyer(cible, requete.as_bytes()) {
            Ok(r) if r.is_empty() => println!("[{compteur}] COOKIE {} → pas de réponse (crash ?)", abbrevier(mutation)),
            Ok(_) => {}
            Err(e) => println!("[{compteur}] COOKIE {} → {e}", abbrevier(mutation)),
        }
    }
    // Flood de cookies (équivalent s_repeat)
    for &n in &[100, 500, 1000, 5000] {
        let cookies: String = (0..n).map(|i| format!("Cookie: auth{i}=val{i}\r\n")).collect();
        let requete = format!("GET / HTTP/1.1\r\nHost: fuzz\r\n{cookies}\r\n");
        *compteur += 1;
        match envoyer(cible, requete.as_bytes()) {
            Ok(r) if r.is_empty() => println!("[{compteur}] {n} cookies → pas de réponse (crash ?)"),
            Ok(_) => {}
            Err(e) => println!("[{compteur}] {n} cookies → {e}"),
        }
    }
}

fn abbrevier(s: &str) -> String {
    if s.len() <= 40 {
        s.replace('\n', "\\n").replace('\r', "\\r").replace('\0', "\\0")
    } else {
        format!("{}… ({}o)", &s[..20].replace('\n', "\\n").replace('\r', "\\r"), s.len())
    }
}

fn main() {
    let cible = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: exo05_http_fuzzer <hôte:port>");
        std::process::exit(1);
    });
    let mut compteur = 0usize;

    eprintln!("=== Block VERBES ===");
    block_verbes(&cible, &mut compteur);
    eprintln!("=== Block HEADERS ===");
    block_headers(&cible, &mut compteur);
    eprintln!("=== Block POST ===");
    block_post(&cible, &mut compteur);
    eprintln!("=== Block COOKIE ===");
    block_cookie(&cible, &mut compteur);

    eprintln!("{compteur} mutations envoyées.");
}
