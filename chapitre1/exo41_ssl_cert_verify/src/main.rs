use native_tls::{Certificate, TlsConnector};
use std::error::Error;
use std::io::{self, Write};
use std::net::TcpStream;
use x509_parser::objects::{oid2abbrev, oid_registry};
use x509_parser::x509::X509Name;

fn print_name(name: &X509Name) {
    for field in name.iter_attributes() {
        let oid = field.attr_type();
        let label = oid2abbrev(oid, oid_registry()).map_or_else(|_| oid.to_id_string(), str::to_string);
        // T61String et BMPString ne sont pas en UTF-8 : leurs octets sont montrés échappés
        let value = field.as_str().map_or_else(|_| field.as_slice().escape_ascii().to_string(), str::to_string);
        println!("{label:>30}: {value}");
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, cafile, host] = args.as_slice() else {
        eprintln!("Usage: {} <fichier_autorité.pem> <hôte[:port]>", args[0]);
        eprintln!("Contrairement à l'exemple du livre, les noms alternatifs du certificat priment sur son CN.");
        std::process::exit(1);
    };
    let authorities = Certificate::stack_from_pem(&std::fs::read(cafile)?)?;
    if authorities.is_empty() {
        return Err(format!("Aucun certificat PEM dans {cafile}").into());
    }
    let mut connector = TlsConnector::builder();
    connector.disable_built_in_roots(true);
    for authority in authorities {
        connector.add_root_certificate(authority);
    }
    let (name, port) = match host.split_once(':').map(|(name, port)| (name, port.parse())) {
        Some((name, Ok(port))) => (name, port),
        _ => (host.as_str(), 443),
    };
    let stream = TcpStream::connect((name, port))?;
    let mut tls = connector.build()?.connect(name, stream).map_err(|e| format!("Connexion TLS refusée: {e}"))?;
    println!("Certificat vérifié pour {name}");
    let der = tls.peer_certificate()?.ok_or("Aucun certificat reçu")?.to_der()?;
    let (_, cert) = x509_parser::parse_x509_certificate(&der)?;
    println!("Certificat de:");
    print_name(cert.subject());
    println!("Émis par:");
    print_name(cert.issuer());
    write!(tls, "GET / HTTP/1.0\r\nHost: {host}\r\n\r\n")?;
    let received = io::copy(&mut tls, &mut io::stdout());
    println!();
    received.map_err(|e| format!("Fin de connexion anormale, réponse peut-être incomplète: {e}"))?;
    Ok(())
}
