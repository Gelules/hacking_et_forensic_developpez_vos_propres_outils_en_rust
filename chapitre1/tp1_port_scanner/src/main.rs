use std::env;
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

// Quand les adresses d'un nom donnent des résultats différents, le plus instructif l'emporte.
fn probe(addrs: &[SocketAddr], port: u16) -> (char, &'static str) {
    let mut state = ('?', "injoignable");
    for mut addr in addrs.iter().copied() {
        addr.set_port(port);
        // Linux renvoie un SYN perdu au bout d'une seconde : 4 s laissent le temps de plusieurs essais.
        match TcpStream::connect_timeout(&addr, Duration::from_secs(4)).map_err(|e| e.kind()) {
            Ok(_) => return ('+', "ouvert"),
            Err(ErrorKind::ConnectionRefused) => state = ('-', "fermé"),
            Err(ErrorKind::TimedOut) if state.0 == '?' => state = ('?', "délai dépassé"),
            Err(_) => {}
        }
    }
    state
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
    let mut reachable = false;
    for port in [21, 22, 25, 53, 80, 139, 443, 1080, 3128, 8080, 8081] {
        let (mark, state) = probe(&addrs, port);
        reachable |= state != "injoignable";
        println!("[{mark}] Port {port} {state}");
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
        assert_eq!(probe(&addrs, port), ('+', "ouvert"));
    }

    #[test]
    fn distingue_un_port_ferme_d_une_adresse_injoignable() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let local = "127.0.0.1:0".parse().unwrap();
        // Le noyau refuse une connexion TCP vers l'adresse de diffusion, sans rien émettre.
        let broadcast = "255.255.255.255:0".parse().unwrap();
        assert_eq!(probe(&[broadcast], port), ('?', "injoignable"));
        assert_eq!(probe(&[local, broadcast], port), ('-', "fermé"));
    }

    // Une fois la file d'attente pleine, le noyau ignore les demandes de connexion.
    fn saturated() -> (TcpListener, SocketAddr, Vec<TcpStream>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let mut clients = Vec::new();
        while let Ok(client) = TcpStream::connect_timeout(&addr, Duration::from_millis(200)) {
            clients.push(client);
        }
        (listener, addr, clients)
    }

    #[test]
    fn signale_un_delai_depasse() {
        let (_listener, addr, _clients) = saturated();
        assert_eq!(probe(&[addr], addr.port()), ('?', "délai dépassé"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn un_seul_syn_perdu_ne_fausse_pas_le_resultat() {
        let (listener, addr, _clients) = saturated();
        let state = std::thread::spawn(move || probe(&[addr], addr.port()));
        std::thread::sleep(Duration::from_millis(500));
        listener.accept().unwrap();
        assert_eq!(state.join().unwrap(), ('+', "ouvert"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn un_refus_l_emporte_sur_un_delai_depasse() {
        let (_listener, addr, _clients) = saturated();
        // Sous Linux, 127.0.0.2 est aussi la machine locale, et ce port y est fermé.
        let closed = "127.0.0.2:0".parse().unwrap();
        assert_eq!(probe(&[closed, addr], addr.port()), ('-', "fermé"));
    }
}
