use std::net::ToSocketAddrs;

fn main() {
    let host = std::env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    match (host.as_str(), 0u16).to_socket_addrs() {
        Ok(addrs) => {
            for addr in addrs {
                println!("{}: {}", host, addr.ip());
            }
        }
        Err(e) => {
            eprintln!("Résolution impossible: {e}");
            std::process::exit(1);
        }
    }
}
