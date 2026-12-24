use native_tls::{Certificate, TlsConnector};
use std::error::Error;
use std::io::{self, Write};
use std::net::TcpStream;
use std::time::Duration;
use x509_parser::objects::{oid2abbrev, oid_registry};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    let [_, cafile, host] = args.as_slice() else {
        eprintln!("Usage: {} <fichier_autorité.pem> <hôte[:port]>", args[0].display());
        eprintln!("Contrairement à l'exemple du livre, l'hôte est cherché dans les noms alternatifs du certificat ; OpenSSL 4 ignore son CN.");
        std::process::exit(1);
    };
    let host = host.to_str().ok_or("L'hôte n'est pas en UTF-8")?;
    let authorities = Certificate::stack_from_pem(&std::fs::read(cafile)?)?;
    if authorities.is_empty() {
        return Err(format!("Aucun certificat PEM dans {}", cafile.display()).into());
    }
    let mut connector = TlsConnector::builder();
    connector.disable_built_in_roots(true);
    for authority in authorities {
        connector.add_root_certificate(authority);
    }
    let (name, port) = match host.split_once(':') {
        Some((name, port)) if !port.contains(':') => (name, port.parse().map_err(|_| "port invalide")?),
        _ => (host, 443),
    };
    let stream = TcpStream::connect((name, port))?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    let mut tls = connector.build()?.connect(name, stream).map_err(|e| format!("Connexion TLS refusée: {e}"))?;
    let mut stdout = io::stdout();
    writeln!(stdout, "Certificat vérifié pour {name}")?;
    let der = tls.peer_certificate()?.ok_or("Aucun certificat reçu")?.to_der()?;
    let (_, cert) = x509_parser::parse_x509_certificate(&der)?;
    for (title, name) in [("Certificat de:", cert.subject()), ("Émis par:", cert.issuer())] {
        writeln!(stdout, "{title}")?;
        for field in name.iter_attributes() {
            let oid = field.attr_type();
            let label = oid2abbrev(oid, oid_registry()).map_or_else(|_| oid.to_id_string(), str::to_string);
            // T61String et BMPString ne sont pas en UTF-8 : leurs octets sont montrés échappés
            let value = field.as_str().map_or_else(|_| field.as_slice().escape_ascii().to_string(), str::to_string);
            writeln!(stdout, "{label:>30}: {value}")?;
        }
    }
    write!(tls, "GET / HTTP/1.0\r\nHost: {host}\r\n\r\n")?;
    let received = io::copy(&mut tls, &mut stdout);
    writeln!(stdout)?;
    received.map_err(|e| format!("Fin de connexion anormale, réponse peut-être incomplète: {e}"))?;
    Ok(())
}
