use std::net::ToSocketAddrs;

fn main() {
    let host = std::env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    match (host.as_str(), 80u16).to_socket_addrs() {
        Ok(addrs) => {
            for addr in addrs {
                println!("Famille: {:?}, Adresse: {}", if addr.is_ipv4() { "IPv4" } else { "IPv6" }, addr);
            }
        }
        Err(e) => eprintln!("Erreur: {e}"),
    }
}
