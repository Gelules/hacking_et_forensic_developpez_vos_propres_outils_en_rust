// Ailleurs que sous Linux, native-tls ignore SSL_CERT_FILE
#![cfg(target_os = "linux")]

use native_tls::{Identity, TlsAcceptor};
use rcgen::{generate_simple_self_signed, CertifiedKey};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};

/// Page latin-1 plus longue que ce que retient un tube, 64 Kio.
fn page() -> Vec<u8> {
    [b"HTTP/1.0 200 OK\r\n\r\n".as_slice(), &b"d\xe9j\xe0 vu ".repeat(20_000)].concat()
}

/// Rend l'outil, prêt à joindre un serveur TLS local dont il connaît le certificat, autosigné au nom de `name`.
fn tool(file: &str, name: &str, close_notify: bool) -> Command {
    let CertifiedKey { cert, signing_key } = generate_simple_self_signed([name.to_string()]).unwrap();
    let identity = Identity::from_pkcs8(cert.pem().as_bytes(), signing_key.serialize_pem().as_bytes()).unwrap();
    let acceptor = TlsAcceptor::new(identity).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        let Ok(mut tls) = acceptor.accept(listener.accept().unwrap().0) else { return };
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            tls.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        tls.write_all(&page()).unwrap();
        if close_notify {
            tls.shutdown().unwrap();
        }
    });
    let ca = Path::new(env!("CARGO_TARGET_TMPDIR")).join(file);
    std::fs::write(&ca, cert.pem()).unwrap();
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo40_ssl_connect"));
    tool.arg(host).env_clear().env("SSL_CERT_FILE", ca);
    tool
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

#[test]
fn affiche_les_octets_de_la_page() {
    let out = tool("exo40_propre.pem", "127.0.0.1", true).output().unwrap();
    assert!(contains(&out.stdout, &page()), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success());
}

#[test]
fn affiche_puis_signale_une_page_sans_close_notify() {
    let out = tool("exo40_coupe.pem", "127.0.0.1", false).output().unwrap();
    assert!(contains(&out.stdout, &page()), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!out.status.success());
}

#[test]
fn refuse_un_certificat_inconnu_ou_au_nom_d_un_autre_hote() {
    let unknown = tool("exo40_inconnu.pem", "127.0.0.1", true).env_clear().output().unwrap();
    for out in [unknown, tool("exo40_nom.pem", "autre.essai", true).output().unwrap()] {
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(contains(&out.stderr, "Connexion TLS refusée".as_bytes()));
    }
}

#[test]
fn signale_un_port_invalide() {
    let out = Command::new(env!("CARGO_BIN_EXE_exo40_ssl_connect")).arg("127.0.0.1:99999").output().unwrap();
    assert!(contains(&out.stderr, b"port invalide"), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn signale_une_sortie_fermee() {
    for lines in [0, 1] {
        let mut tool = tool(&format!("exo40_ferme{lines}.pem"), "127.0.0.1", true);
        let mut tool = tool.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        BufReader::new(tool.stdout.take().unwrap()).lines().take(lines).for_each(drop);
        let out = tool.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(contains(&out.stderr, b"BrokenPipe"), "{}", String::from_utf8_lossy(&out.stderr));
    }
}
