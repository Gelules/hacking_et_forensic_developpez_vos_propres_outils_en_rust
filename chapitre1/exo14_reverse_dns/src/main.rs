use std::error::Error;
use std::net::IpAddr;

fn nom_de(ip: &str) -> Result<String, Box<dyn Error>> {
    Ok(dns_lookup::lookup_addr(&ip.parse::<IpAddr>()?)?)
}

fn main() {
    let ip = std::env::args().nth(1).unwrap_or_else(|| "8.8.8.8".into());
    match nom_de(&ip) {
        Ok(nom) => println!("{ip} -> {nom}"),
        Err(e) => {
            eprintln!("Résolution inverse impossible pour {ip}: {e}");
            std::process::exit(1);
        }
    }
}
