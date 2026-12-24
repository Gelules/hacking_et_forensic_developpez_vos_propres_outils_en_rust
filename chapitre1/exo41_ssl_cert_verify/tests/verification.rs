use native_tls::{Identity, TlsAcceptor};
use rcgen::{date_time_ymd, string::BmpString, BasicConstraints, CertificateParams, CertifiedIssuer, DnType, DnValue, IsCa, KeyPair};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};

fn authority(name: &str) -> CertifiedIssuer<'static, KeyPair> {
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.distinguished_name.push(DnType::CommonName, name);
    CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap()
}

/// Page latin-1 plus longue que ce que retient un tube, 64 Kio.
fn page() -> Vec<u8> {
    [b"HTTP/1.0 200 OK\r\n\r\n".as_slice(), &b"d\xe9j\xe0 vu ".repeat(20_000), b"fin"].concat()
}

/// Rend l'outil, prêt à joindre un serveur TLS local dont le certificat, au nom de `name`, expire en `year`.
/// Le système connaît l'autorité qui l'a signé ; le fichier donné à l'outil ne la contient que si `trusted`.
fn tool(dir: &str, name: &str, year: i32, trusted: bool, close_notify: bool) -> Command {
    let issuer = authority("Autorité d'essai");
    let mut params = CertificateParams::new([name.to_string()]).unwrap();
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
        if close_notify {
            tls.shutdown().unwrap();
        }
    });
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (system, cafile) = (dir.join("systeme.pem"), dir.join("fichier.pem"));
    std::fs::write(&system, issuer.pem()).unwrap();
    let other = authority("Autre autorité").pem();
    std::fs::write(&cafile, if trusted { other + &issuer.pem() } else { other }).unwrap();
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo41_ssl_cert_verify"));
    tool.arg(cafile).arg(host).env_clear().env("SSL_CERT_FILE", system);
    tool
}

#[test]
fn affiche_le_certificat_verifie_puis_toute_la_page() {
    let out = tool("exo41_valide", "127.0.0.1", 4000, true, true).output().unwrap();
    let end = out.stdout.windows(page().len()).position(|window| window == page());
    let end = end.unwrap_or_else(|| panic!("{}{}", out.stdout.escape_ascii(), String::from_utf8_lossy(&out.stderr)));
    let lines: Vec<&str> = std::str::from_utf8(&out.stdout[..end]).unwrap().lines().map(str::trim).collect();
    let subject = ["Certificat de:", "CN: serveur.essai", "O: Société d'essai", r"L: \x00N\x00\xee\x00m\x00e\x00s"];
    assert_eq!(lines, [["Certificat vérifié pour 127.0.0.1"].as_slice(), &subject, &["Émis par:", "CN: Autorité d'essai"]].concat());
    assert!(out.status.success());
}

#[test]
fn signale_une_page_sans_close_notify() {
    let out = tool("exo41_coupe", "127.0.0.1", 4000, true, false).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Fin de connexion anormale"));
}

#[test]
fn refuse_un_certificat_expire_d_un_autre_hote_ou_d_une_autre_autorite() {
    for mut tool in [
        tool("exo41_expire", "127.0.0.1", 2001, true, true),
        tool("exo41_nom", "autre.essai", 4000, true, true),
        tool("exo41_autorite", "127.0.0.1", 4000, false, true),
    ] {
        let out = tool.output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{}", String::from_utf8_lossy(&out.stderr));
        assert!(String::from_utf8_lossy(&out.stderr).contains("Connexion TLS refusée"));
        assert!(out.stdout.is_empty(), "{}", out.stdout.escape_ascii());
    }
}

#[test]
fn signale_un_port_invalide() {
    let cafile = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exo41_port.pem");
    std::fs::write(&cafile, authority("Autorité d'essai").pem()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_exo41_ssl_cert_verify")).arg(cafile).arg("127.0.0.1:99999").output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("port invalide"), "{out:?}");
}

#[test]
fn signale_une_sortie_fermee() {
    // Dès le début, puis pendant la page, qui commence à la huitième ligne
    for lines in [0, 8] {
        let mut tool = tool(&format!("exo41_ferme{lines}"), "127.0.0.1", 4000, true, true);
        let mut tool = tool.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        BufReader::new(tool.stdout.take().unwrap()).lines().take(lines).for_each(drop);
        let out = tool.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("BrokenPipe"));
    }
}

#[test]
#[cfg(target_os = "linux")]
fn lit_un_fichier_d_autorite_au_nom_latin1() {
    use std::os::unix::ffi::OsStrExt;
    let cafile = Path::new(env!("CARGO_TARGET_TMPDIR")).join(std::ffi::OsStr::from_bytes(b"exo41_vid\xe9.pem"));
    std::fs::write(&cafile, "").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_exo41_ssl_cert_verify")).arg(cafile).arg("127.0.0.1").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Aucun certificat PEM"));
}
