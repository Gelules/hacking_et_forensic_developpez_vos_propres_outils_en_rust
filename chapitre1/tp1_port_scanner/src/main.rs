use std::env;
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

// Du moins au plus instructif : quand les adresses d'un nom diffèrent, le plus grand l'emporte.
#[derive(Debug, PartialEq, PartialOrd)]
enum State {
    Unreachable,
    TimedOut,
    Closed,
    Open,
}

fn probe(addrs: &[SocketAddr], port: u16) -> State {
    let mut best = State::Unreachable;
    for mut addr in addrs.iter().copied() {
        addr.set_port(port);
        // Linux renvoie un SYN perdu après 1 s, puis 3 s : un délai plus court fausserait le résultat.
        let state = match TcpStream::connect_timeout(&addr, Duration::from_secs(4)) {
            Ok(_) => return State::Open,
            Err(e) if e.kind() == ErrorKind::ConnectionRefused => State::Closed,
            Err(e) if e.kind() == ErrorKind::TimedOut => State::TimedOut,
            Err(_) => State::Unreachable,
        };
        if state > best {
            best = state;
        }
    }
    best
}

fn main() {
    let host = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: tp1_port_scanner <host>");
        std::process::exit(1);
    });
    let addrs: Vec<SocketAddr> = match (host.as_str(), 0).to_socket_addrs() {
        Ok(addrs) => addrs.collect(),
        Err(e) => {
            eprintln!("Hôte introuvable: {host}: {e}");
            std::process::exit(1);
        }
    };
    let ports = [21, 22, 25, 53, 80, 139, 443, 1080, 3128, 8080, 8081];
    let mut reachable = false;
    for port in ports {
        let state = probe(&addrs, port);
        reachable |= state != State::Unreachable;
        match state {
            State::Open => println!("[+] Port {port} ouvert"),
            State::Closed => println!("[-] Port {port} fermé"),
            State::TimedOut => println!("[?] Port {port} délai dépassé"),
            State::Unreachable => println!("[?] Port {port} injoignable"),
        }
    }
    if !reachable {
        eprintln!("Hôte injoignable: {host}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn essaie_toutes_les_adresses_du_nom() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let addrs = ["[::1]:0", "127.0.0.1:0"].map(|a| a.parse().unwrap());
        assert_eq!(probe(&addrs, port), State::Open);
    }

    #[test]
    fn distingue_un_port_ferme_d_une_adresse_injoignable() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let local = "127.0.0.1:0".parse().unwrap();
        // Le noyau refuse une connexion TCP vers l'adresse de diffusion, sans rien émettre.
        let broadcast = "255.255.255.255:0".parse().unwrap();
        assert_eq!(probe(&[broadcast], port), State::Unreachable);
        assert_eq!(probe(&[local, broadcast], port), State::Closed);
    }

    #[test]
    fn signale_un_delai_depasse() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        // Une fois la file d'attente pleine, le noyau ignore les demandes de connexion.
        let mut clients = Vec::new();
        while let Ok(client) = TcpStream::connect_timeout(&addr, Duration::from_millis(200)) {
            clients.push(client);
        }
        assert_eq!(probe(&[addr], addr.port()), State::TimedOut);
    }
}
