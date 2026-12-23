use std::io;

fn main() {
    let host = std::env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    // Sans type de socket imposé, la libc rend une entrée par adresse et par protocole.
    let entrees = dns_lookup::getaddrinfo(Some(&host), None, None)
        .map_err(io::Error::from)
        .and_then(Iterator::collect::<io::Result<Vec<_>>>);
    match entrees {
        Ok(entrees) => {
            for (i, entree) in entrees.iter().enumerate() {
                println!("{i:2}: {}", entree.sockaddr.ip());
            }
        }
        Err(e) => {
            eprintln!("Erreur: {e}");
            std::process::exit(1);
        }
    }
}
