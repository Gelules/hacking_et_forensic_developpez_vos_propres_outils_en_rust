use std::net::ToSocketAddrs;

fn main() {
    let host = std::env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    // La bibliothèque standard ne demande à la libc que les entrées TCP (SOCK_STREAM).
    match (host.as_str(), 0u16).to_socket_addrs() {
        Ok(addrs) => {
            for (i, addr) in addrs.enumerate() {
                println!("{i:<2}: {}", addr.ip());
            }
        }
        Err(e) => {
            eprintln!("Erreur: {e}");
            std::process::exit(1);
        }
    }
}
