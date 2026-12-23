#![cfg(unix)]
use native_tls::{Identity, TlsAcceptor};
use openssl::asn1::Asn1Time;
use openssl::ec::{EcGroup, EcKey};
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::PKey;
use openssl::x509::extension::SubjectAlternativeName;
use openssl::x509::{X509Name, X509};
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Duration;
use std::{fs, thread};

/// Certificat autosigné pour une adresse, valable un jour, et sa clé.
fn certificate(address: &str) -> (Vec<u8>, Vec<u8>) {
    let curve = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
    let key = PKey::from_ec_key(EcKey::generate(&curve).unwrap()).unwrap();
    let mut name = X509Name::builder().unwrap();
    name.append_entry_by_text("CN", address).unwrap();
    let name = name.build();
    let mut cert = X509::builder().unwrap();
    cert.set_version(2).unwrap();
    cert.set_subject_name(&name).unwrap();
    cert.set_issuer_name(&name).unwrap();
    cert.set_pubkey(&key).unwrap();
    cert.set_not_before(&Asn1Time::days_from_now(0).unwrap()).unwrap();
    cert.set_not_after(&Asn1Time::days_from_now(1).unwrap()).unwrap();
    let address = SubjectAlternativeName::new()
        .ip(address)
        .build(&cert.x509v3_context(None, None))
        .unwrap();
    cert.append_extension(address).unwrap();
    cert.sign(&key, MessageDigest::sha256()).unwrap();
    (cert.build().to_pem().unwrap(), key.private_key_to_pem_pkcs8().unwrap())
}

/// Cherche des mots sur un faux serveur POP3 sur TLS, à 127.0.0.1, qui envoie d'avance toutes
/// ses réponses, puis coupe. L'outil est tué s'il n'a pas fini en 5 secondes.
/// Rend sa sortie et les commandes reçues par le serveur.
fn run(test: &str, words: &[u8], cert_address: &str, trusted: bool, replies: &'static [u8]) -> (Output, String) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    fs::create_dir_all(&dir).unwrap();
    let words_file = dir.join(OsStr::from_bytes(b"cl\xe9s.txt"));
    fs::write(&words_file, words).unwrap();
    let (cert, key) = certificate(cert_address);
    fs::write(dir.join("cert.pem"), &cert).unwrap();
    let identity = Identity::from_pkcs8(&cert, &key).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (client, _) = listener.accept().unwrap();
        let mut received = String::new();
        if let Ok(mut client) = TlsAcceptor::new(identity).unwrap().accept(client) {
            client.write_all(replies).ok();
            client.get_ref().shutdown(Shutdown::Write).ok();
            client.read_to_string(&mut received).ok();
        }
        received
    });
    let mut tool = Command::new(env!("CARGO_BIN_EXE_script13_pop3_search"));
    if trusted {
        tool.env("SSL_CERT_FILE", dir.join("cert.pem"));
    }
    let mut tool = tool
        .args([&addr, "moi", "secret"])
        .arg(words_file)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    for _ in 0..500 {
        if tool.try_wait().unwrap().is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    tool.kill().ok();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(&addr).ok();
    (tool.wait_with_output().unwrap(), received.join().unwrap())
}

#[test]
fn searches_the_decoded_subject_only() {
    // en Latin-1 avec une ligne vide, puis en UTF-8 avec une marque d'ordre des octets
    for words in [&b"r\xe9union\r\n\r\nFACTURE\r\n"[..], "\u{feff}réunion\nFacture".as_bytes()] {
        // le serveur coupe sans répondre à QUIT
        let (out, received) = run(
            "subject",
            words,
            "127.0.0.1",
            true,
            b"+OK pret\r\n+OK\r\n+OK\r\n+OK\r\n1 10\r\n2 20\r\n3 30\r\n4 40\r\n.\r\n\
              +OK\r\nSubject: Votre CV\r\n\r\nfacture\r\n . \r\nD\xe9j\xe0\r\n.\r\n\
              +OK\r\nSubject: =?utf-8?q?R=C3=A9union_budget?=\r\n\r\nx\r\n.\r\n\
              +OK\r\nSubject: Rappel concernant le\r\n dossier Facture en retard\r\n\r\nx\r\n.\r\n\
              +OK\r\nFrom: a@b.fr\r\n\r\nSubject: facture\r\n.\r\n",
        );
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Réunion budget\nRappel concernant le dossier Facture en retard\n"
        );
        assert_eq!(
            received,
            "USER moi\r\nPASS secret\r\nLIST\r\nRETR 1\r\nRETR 2\r\nRETR 3\r\nRETR 4\r\nQUIT\r\n"
        );
    }
}

#[test]
fn unverified_certificate_is_refused_before_the_password() {
    for (test, cert_address, trusted) in [("unknown", "127.0.0.1", false), ("other", "127.0.0.2", true)] {
        let (out, received) = run(test, b"x", cert_address, trusted, b"+OK pret\r\n+OK\r\n+OK\r\n");
        assert_eq!(out.status.code(), Some(1), "{test}: {out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("certificate"), "{test}: {out:?}");
        assert!(received.is_empty(), "{test}: {received}");
    }
}

#[test]
fn unreadable_headers_are_reported_and_the_next_message_is_checked() {
    let (out, _) = run(
        "unreadable",
        b"facture",
        "127.0.0.1",
        true,
        b"+OK pret\r\n+OK\r\n+OK\r\n+OK\r\n1 10\r\n2 20\r\n.\r\n\
          +OK\r\n espace en tete\r\nSubject: x\r\n\r\n.\r\n\
          +OK\r\nSubject: facture\r\n\r\n.\r\n+OK\r\n",
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("Message 1"), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "facture\n");
}

#[test]
fn refused_or_cut_replies_are_failures() {
    let cases: [(&[u8], &str); 3] = [
        (b"+OK pret\r\n+OK\r\n-ERR mot de passe refuse\r\n", "mot de passe refuse"),
        // coupure : le texte de l'erreur dépend de la version d'OpenSSL
        (b"+OK pret\r\n+OK\r\n+OK\r\n+OK\r\n1 10\r\n", "Erreur"),
        (b"+OK pret\r\n+OK\r\n+OK\r\n+OK\r\n1 10\r\n.\r\n-ERR absent\r\n", "absent"),
    ];
    for (replies, reason) in cases {
        let (out, _) = run("failure", b"x", "127.0.0.1", true, replies);
        assert_eq!(out.status.code(), Some(1), "{reason}: {out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(reason), "{reason}: {out:?}");
    }
}
