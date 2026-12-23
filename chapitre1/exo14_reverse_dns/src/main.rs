use std::net::ToSocketAddrs;

fn main() {
    let ip = std::env::args().nth(1).unwrap_or_else(|| "8.8.8.8".into());
    match (ip.as_str(), 0u16).to_socket_addrs() {
        Ok(addrs) => {
            for addr in addrs {
                println!("{ip} -> {addr}");
            }
        }
        Err(e) => eprintln!("Résolution inverse impossible pour {ip}: {e}"),
    }
}
