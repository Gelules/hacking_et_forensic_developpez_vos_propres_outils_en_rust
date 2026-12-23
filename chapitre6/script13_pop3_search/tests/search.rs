use native_tls::{Identity, TlsAcceptor};
use openssl::asn1::Asn1Time;
use openssl::ec::{EcGroup, EcKey};
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::PKey;
use openssl::x509::extension::SubjectAlternativeName;
use openssl::x509::{X509Name, X509};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use std::{env, fs, process};

/// Certificat autosigné pour 127.0.0.1, valable un jour, et sa clé.
fn certificate() -> (Vec<u8>, Vec<u8>) {
    let curve = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
    let key = PKey::from_ec_key(EcKey::generate(&curve).unwrap()).unwrap();
    let mut name = X509Name::builder().unwrap();
    name.append_entry_by_text("CN", "127.0.0.1").unwrap();
    let name = name.build();
    let mut cert = X509::builder().unwrap();
    cert.set_version(2).unwrap();
    cert.set_subject_name(&name).unwrap();
    cert.set_issuer_name(&name).unwrap();
    cert.set_pubkey(&key).unwrap();
    cert.set_not_before(&Asn1Time::days_from_now(0).unwrap()).unwrap();
    cert.set_not_after(&Asn1Time::days_from_now(1).unwrap()).unwrap();
    let address = SubjectAlternativeName::new()
        .ip("127.0.0.1")
        .build(&cert.x509v3_context(None, None))
        .unwrap();
    cert.append_extension(address).unwrap();
    cert.sign(&key, MessageDigest::sha256()).unwrap();
    (cert.build().to_pem().unwrap(), key.private_key_to_pem_pkcs8().unwrap())
}

/// Faux serveur POP3 sur TLS : une réponse par commande reçue, puis il coupe.
/// Rend les commandes reçues.
fn server(identity: Identity, replies: &'static [&'static [u8]]) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let received = thread::spawn(move || {
        let (client, _) = listener.accept().unwrap();
        let mut received = Vec::new();
        let Ok(client) = TlsAcceptor::new(identity).unwrap().accept(client) else {
            return received;
        };
        let mut client = BufReader::new(client);
        client.get_mut().write_all(b"+OK pret\r\n").unwrap();
        for reply in replies {
            let mut command = String::new();
            if client.read_line(&mut command).unwrap_or(0) == 0 {
                break;
            }
            received.push(command.trim_end().to_string());
            client.get_mut().write_all(reply).unwrap();
        }
        received
    });
    (addr, received)
}

/// Cherche « réunion » et « facture » ; l'outil est tué s'il n'a pas fini en 5 secondes.
/// Rend sa sortie et les commandes reçues par le serveur.
fn run(test: &str, trusted: bool, replies: &'static [&'static [u8]]) -> (Output, Vec<String>) {
    let dir = env::temp_dir().join(format!("script13_{test}_{}", process::id()));
    fs::create_dir(&dir).unwrap();
    let (cert, key) = certificate();
    fs::write(dir.join("cert.pem"), &cert).unwrap();
    fs::write(dir.join("mots.txt"), b"r\xe9union\r\n\r\nFACTURE\r\n").unwrap();
    let (addr, received) = server(Identity::from_pkcs8(&cert, &key).unwrap(), replies);
    let mut tool = Command::new(env!("CARGO_BIN_EXE_script13_pop3_search"));
    if trusted {
        tool.env("SSL_CERT_FILE", dir.join("cert.pem"));
    }
    let mut tool = tool
        .args([&addr, "moi", "secret"])
        .arg(dir.join("mots.txt"))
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
    let out = tool.wait_with_output().unwrap();
    fs::remove_dir_all(&dir).unwrap();
    // libère le serveur si l'outil ne s'y est pas connecté
    TcpStream::connect(&addr).ok();
    (out, received.join().unwrap())
}

#[test]
fn searches_the_decoded_subject_only() {
    let (out, received) = run(
        "subject",
        true,
        &[
            b"+OK\r\n",
            b"+OK\r\n",
            b"+OK\r\n1 10\r\n2 20\r\n3 30\r\n4 40\r\n.\r\n",
            b"+OK\r\nSubject: Votre CV\r\n\r\nfacture\r\n . \r\nD\xe9j\xe0\r\n.\r\n",
            b"+OK\r\nSubject: =?utf-8?q?R=C3=A9union_budget?=\r\n\r\nx\r\n.\r\n",
            b"+OK\r\nSubject: Rappel concernant le\r\n dossier Facture en retard\r\n\r\nx\r\n.\r\n",
            b"+OK\r\nFrom: a@b.fr\r\n\r\nSubject: facture\r\n.\r\n",
            b"+OK\r\n",
        ],
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "Réunion budget\nRappel concernant le dossier Facture en retard\n"
    );
    assert_eq!(
        received,
        ["USER moi", "PASS secret", "LIST", "RETR 1", "RETR 2", "RETR 3", "RETR 4", "QUIT"]
    );
}

#[test]
fn unknown_certificate_is_refused_before_the_password() {
    let (out, received) = run("unknown", false, &[b"+OK\r\n", b"+OK\r\n"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("certificate"), "{out:?}");
    assert!(received.is_empty(), "{received:?}");
}

#[test]
fn unreadable_headers_are_reported_and_the_next_message_is_checked() {
    let (out, _) = run(
        "unreadable",
        true,
        &[
            b"+OK\r\n",
            b"+OK\r\n",
            b"+OK\r\n1 10\r\n2 20\r\n.\r\n",
            b"+OK\r\n espace en tete\r\nSubject: x\r\n\r\n.\r\n",
            b"+OK\r\nSubject: facture\r\n\r\n.\r\n",
            b"+OK\r\n",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("Message 1"), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "facture\n");
}

#[test]
fn refused_or_cut_replies_are_failures() {
    let cases: [(&[&[u8]], &str); 3] = [
        (&[b"+OK\r\n", b"-ERR mot de passe refuse\r\n"], "mot de passe refuse"),
        // coupure : le texte de l'erreur dépend de la version d'OpenSSL
        (&[b"+OK\r\n", b"+OK\r\n", b"+OK\r\n1 10\r\n"], "Erreur"),
        (&[b"+OK\r\n", b"+OK\r\n", b"+OK\r\n1 10\r\n.\r\n", b"-ERR absent\r\n"], "absent"),
    ];
    for (replies, reason) in cases {
        let (out, _) = run("failure", true, replies);
        assert_eq!(out.status.code(), Some(1), "{reason}: {out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(reason), "{reason}: {out:?}");
    }
}
