// Ailleurs que sous Linux, native-tls ignore SSL_CERT_FILE
#![cfg(target_os = "linux")]

use native_tls::{Identity, TlsAcceptor};
use rcgen::{generate_simple_self_signed, CertifiedKey};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};

const PAGE: &[u8] = b"HTTP/1.0 200 OK\r\n\r\nd\xe9j\xe0 vu";

/// Lance l'outil contre un serveur TLS local dont le certificat autosigné est connu de l'outil si `trusted`.
fn run(name: &str, trusted: bool, close_notify: bool) -> Output {
    let CertifiedKey { cert, signing_key } = generate_simple_self_signed(["127.0.0.1".to_string()]).unwrap();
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
        tls.write_all(PAGE).unwrap();
        if close_notify {
            tls.shutdown().unwrap();
        }
    });
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo40_ssl_connect"));
    tool.arg(host).env_clear();
    let ca = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&ca, cert.pem()).unwrap();
    if trusted {
        tool.env("SSL_CERT_FILE", &ca);
    }
    let out = tool.output().unwrap();
    std::fs::remove_file(&ca).unwrap();
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

#[test]
fn affiche_les_octets_de_la_page() {
    let out = run("exo40_propre.pem", true, true);
    assert!(contains(&out.stdout, PAGE), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success());
}

#[test]
fn affiche_puis_signale_une_page_sans_close_notify() {
    let out = run("exo40_coupe.pem", true, false);
    assert!(contains(&out.stdout, PAGE), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!out.status.success());
}

#[test]
fn refuse_un_certificat_inconnu() {
    let out = run("exo40_inconnu.pem", false, true);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(contains(&out.stderr, "Connexion TLS refusée".as_bytes()));
}
