use native_tls::{Identity, TlsAcceptor};
use rcgen::{date_time_ymd, string::BmpString, BasicConstraints, CertificateParams, CertifiedIssuer, DnType, DnValue, IsCa, KeyPair};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};

fn authority(name: &str) -> CertifiedIssuer<'static, KeyPair> {
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.distinguished_name.push(DnType::CommonName, name);
    CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap()
}

/// Page latin-1 plus longue qu'une lecture de 4096 octets.
fn page() -> Vec<u8> {
    [b"HTTP/1.0 200 OK\r\n\r\n".as_slice(), &b"d\xe9j\xe0 vu ".repeat(1000), b"fin"].concat()
}

/// Lance l'outil contre un serveur TLS local dont le certificat expire en `year`. Le système connaît
/// l'autorité qui l'a signé ; le fichier donné à l'outil ne la contient que si `trusted`.
fn run(name: &str, trusted: bool, year: i32) -> Output {
    let issuer = authority("Autorité d'essai");
    let mut params = CertificateParams::new(["127.0.0.1".to_string()]).unwrap();
    params.not_after = date_time_ymd(year, 1, 1);
    params.distinguished_name.push(DnType::CommonName, "serveur.essai");
    params.distinguished_name.push(DnType::OrganizationName, "Société d'essai");
    params.distinguished_name.push(DnType::LocalityName, DnValue::BmpString(BmpString::try_from("Nîmes").unwrap()));
    let key = KeyPair::generate().unwrap();
    let cert = params.signed_by(&key, &issuer).unwrap();
    let identity = Identity::from_pkcs8(cert.pem().as_bytes(), key.serialize_pem().as_bytes()).unwrap();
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
        tls.shutdown().unwrap();
    });
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let (system, cafile) = (dir.join("systeme.pem"), dir.join("fichier.pem"));
    std::fs::write(&system, issuer.pem()).unwrap();
    let other = authority("Autre autorité").pem();
    std::fs::write(&cafile, if trusted { other + &issuer.pem() } else { other }).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_exo41_ssl_cert_verify"))
        .args([cafile.to_str().unwrap(), &host])
        .env_clear()
        .env("SSL_CERT_FILE", &system)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    out
}

#[test]
fn affiche_le_certificat_verifie_puis_toute_la_page() {
    let out = run("exo41_valide", true, 4000);
    let end = out.stdout.windows(page().len()).position(|window| window == page());
    let end = end.unwrap_or_else(|| panic!("{}{}", out.stdout.escape_ascii(), String::from_utf8_lossy(&out.stderr)));
    let lines: Vec<&str> = std::str::from_utf8(&out.stdout[..end]).unwrap().lines().map(str::trim).collect();
    let subject = ["Certificat de:", "CN: serveur.essai", "O: Société d'essai", r"L: \x00N\x00\xee\x00m\x00e\x00s"];
    assert_eq!(lines, [["Certificat vérifié pour 127.0.0.1"].as_slice(), &subject, &["Émis par:", "CN: Autorité d'essai"]].concat());
    assert!(out.status.success());
}

#[test]
fn refuse_un_certificat_expire_ou_signe_par_une_autorite_absente_du_fichier() {
    for out in [run("exo41_expire", true, 2001), run("exo41_autre", false, 4000)] {
        assert_eq!(out.status.code(), Some(1), "{}", String::from_utf8_lossy(&out.stderr));
        assert!(String::from_utf8_lossy(&out.stderr).contains("Connexion TLS refusée"));
        assert!(out.stdout.is_empty(), "{}", out.stdout.escape_ascii());
    }
}
