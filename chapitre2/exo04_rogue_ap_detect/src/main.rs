// Nécessite root / CAP_NET_RAW.

use pnet::datalink::{self, Channel::Ethernet, Config, DataLinkReceiver, NetworkInterface};
use pnet::packet::dhcp::{DhcpHardwareTypes, DhcpOperations, DhcpPacket, MutableDhcpPacket};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket, MutableEthernetPacket};
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::ipv4::{self, Ipv4Packet, MutableIpv4Packet};
use pnet::packet::udp::{MutableUdpPacket, UdpPacket};
use pnet::packet::Packet;
use pnet::util::MacAddr;
use std::collections::HashSet;
use std::env;
use std::io::{self, Write};
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

const COOKIE: [u8; 4] = [99, 130, 83, 99];

fn interface_par_nom(nom: &str) -> NetworkInterface {
    datalink::interfaces()
        .into_iter()
        .find(|i| i.name == nom)
        .unwrap_or_else(|| {
            let noms: Vec<_> = datalink::interfaces().iter().map(|i| i.name.clone()).collect();
            eprintln!("Interface « {nom} » introuvable. Disponibles : {}", noms.join(", "));
            std::process::exit(1);
        })
}

/// Découverte DHCP de 300 octets, plus ses en-têtes : certains relais ignorent un message plus court (RFC 1542).
fn decouverte(mac: MacAddr) -> [u8; 342] {
    let mut trame = [0; 342];
    let mut eth = MutableEthernetPacket::new(&mut trame).unwrap();
    eth.set_destination(MacAddr::broadcast());
    eth.set_source(mac);
    eth.set_ethertype(EtherTypes::Ipv4);

    let mut ip = MutableIpv4Packet::new(&mut trame[14..]).unwrap();
    ip.set_version(4);
    ip.set_header_length(5);
    ip.set_total_length(328);
    ip.set_ttl(64);
    ip.set_next_level_protocol(IpNextHeaderProtocols::Udp);
    ip.set_source(Ipv4Addr::UNSPECIFIED);
    ip.set_destination(Ipv4Addr::BROADCAST);
    ip.set_checksum(ipv4::checksum(&ip.to_immutable()));

    // La somme de contrôle UDP reste à zéro : elle est facultative en IPv4.
    let mut udp = MutableUdpPacket::new(&mut trame[34..]).unwrap();
    udp.set_source(68);
    udp.set_destination(67);
    udp.set_length(308);

    let mut dhcp = MutableDhcpPacket::new(&mut trame[42..]).unwrap();
    dhcp.set_op(DhcpOperations::Request);
    dhcp.set_htype(DhcpHardwareTypes::Ethernet);
    dhcp.set_hlen(6);
    dhcp.set_xid(0x3903_f326);
    dhcp.set_chaddr(mac);
    // Option 53, le type du message : 1, une découverte.
    dhcp.set_options(&[&COOKIE[..], &[53, 1, 1, 255]].concat());
    trame
}

/// Vrai si le type du message (option 53) est 2, une offre : c'est la réponse d'un serveur à une découverte.
fn est_une_offre(options: &[u8]) -> bool {
    let Some(mut options) = options.strip_prefix(&COOKIE) else { return false };
    loop {
        options = match options {
            [53, 1, genre, ..] => return *genre == 2,
            [0, reste @ ..] => reste,
            [code, taille, reste @ ..] if *code != 255 => reste.get(usize::from(*taille)..).unwrap_or_default(),
            _ => return false,
        };
    }
}

/// MAC et IP du serveur, si cette trame est une offre DHCP.
fn serveur(trame: &[u8]) -> Option<(MacAddr, Ipv4Addr)> {
    let eth = EthernetPacket::new(trame).filter(|p| p.get_ethertype() == EtherTypes::Ipv4)?;
    let ip = Ipv4Packet::new(eth.payload()).filter(|p| p.get_next_level_protocol() == IpNextHeaderProtocols::Udp)?;
    let udp = UdpPacket::new(ip.payload()).filter(|p| p.get_destination() == 68)?;
    let dhcp = DhcpPacket::new(udp.payload()).filter(|p| p.get_op() == DhcpOperations::Reply)?;
    est_une_offre(dhcp.payload()).then(|| (eth.get_source(), ip.get_source()))
}

/// Affiche une fois chaque serveur DHCP qui répond avant `delai`, et rend leur nombre.
fn ecouter(rx: &mut dyn DataLinkReceiver, delai: Duration, sortie: &mut impl Write) -> io::Result<usize> {
    let debut = Instant::now();
    let mut serveurs = HashSet::new();
    while debut.elapsed() < delai {
        let trame = match rx.next() {
            Ok(trame) => trame,
            Err(e) if e.kind() == io::ErrorKind::TimedOut => continue,
            Err(e) => return Err(e),
        };
        let Some((mac, ip)) = serveur(trame) else { continue };
        if serveurs.insert((mac, ip)) { writeln!(sortie, "{mac}\t{ip}")?; }
    }
    Ok(serveurs.len())
}

fn main() {
    let mut args = env::args().skip(1);
    let Some(nom) = args.next() else {
        eprintln!("Usage: exo04_rogue_ap_detect <interface> [délai_s]");
        std::process::exit(1);
    };
    let delai = args.next().map_or(10, |d| d.parse().unwrap_or_else(|_| {
        eprintln!("Délai invalide : {d}");
        std::process::exit(1);
    }));
    let iface = interface_par_nom(&nom);
    let mac = iface.mac.filter(|mac| !mac.is_zero()).unwrap_or_else(|| {
        eprintln!("{nom} n'a pas d'adresse MAC : il faut une interface Ethernet ou Wi-Fi");
        std::process::exit(1);
    });

    // Sans ce délai de lecture, l'écoute ne finirait jamais sur un réseau muet.
    let config = Config { read_timeout: Some(Duration::from_millis(100)), ..Default::default() };
    let (mut tx, mut rx) = match datalink::channel(&iface, config) {
        Ok(Ethernet(tx, rx)) => (tx, rx),
        Ok(_) => {
            eprintln!("Type de canal non supporté");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    tx.send_to(&decouverte(mac), None).unwrap().unwrap_or_else(|e| {
        eprintln!("Envoi : {e}");
        std::process::exit(1);
    });
    eprintln!("Découverte DHCP envoyée sur {nom}, attente de {delai} s…");
    match ecouter(&mut *rx, Duration::from_secs(delai), &mut io::stdout()) {
        Ok(0) => eprintln!("Aucun serveur DHCP n'a répondu."),
        Ok(n) => {
            eprintln!("Serveurs DHCP : {n}. Un serveur inconnu trahit un routeur ou un point d'accès indésirable.");
            eprintln!("Un point d'accès qui ne distribue pas d'adresses sur ce réseau n'est pas détecté.");
        }
        Err(e) => {
            eprintln!("Écoute interrompue sur {nom} (interface éteinte ?): {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Message DHCP d'un serveur vers un client, de ce genre : 2, une offre ; 5, un accord.
    /// Un octet de remplissage et une autre option précèdent le genre.
    fn reponse(serveur: u8, genre: u8) -> Vec<u8> {
        let mut bootp = [0; 236];
        bootp[0] = 2;
        [
            &[2, 0, 0, 0, 0, 10, 2, 0, 0, 0, 0, serveur, 8, 0][..],
            &[0x45, 0, 1, 23, 0, 0, 0, 0, 64, 17, 0, 0, 192, 168, 1, serveur, 192, 168, 1, 50],
            &[0, 67, 0, 68, 1, 3, 0, 0],
            &bootp,
            &COOKIE,
            &[0, 54, 4, 192, 168, 1, serveur, 53, 1, genre, 255],
        ]
        .concat()
    }

    /// Rend les trames une à une, puis cette erreur sans fin.
    struct FauxReseau {
        trames: std::vec::IntoIter<Vec<u8>>,
        courante: Vec<u8>,
        fin: io::ErrorKind,
    }

    impl DataLinkReceiver for FauxReseau {
        fn next(&mut self) -> io::Result<&[u8]> {
            self.courante = self.trames.next().ok_or(self.fin)?;
            Ok(&self.courante)
        }
    }

    fn ecoute(trames: Vec<Vec<u8>>, delai: Duration, fin: io::ErrorKind) -> (io::Result<usize>, String) {
        let mut sortie = Vec::new();
        let mut rx = FauxReseau { trames: trames.into_iter(), courante: Vec::new(), fin };
        let resultat = ecouter(&mut rx, delai, &mut sortie);
        (resultat, String::from_utf8(sortie).unwrap())
    }

    #[test]
    fn decouverte_identique_a_celle_de_scapy() {
        // Ether/IP/UDP/BOOTP/DHCP, options complétées à 64 octets.
        let mut attendue = b"\xff\xff\xff\xff\xff\xff\x02\0\0\0\0\x0a\x08\0\
            \x45\0\x01\x48\0\0\0\0\x40\x11\x79\xa6\0\0\0\0\xff\xff\xff\xff\0\x44\0\x43\x01\x34\0\0\
            \x01\x01\x06\0\x39\x03\xf3\x26\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x02\0\0\0\0\x0a".to_vec();
        attendue.resize(42 + 236, 0);
        attendue.extend(b"\x63\x82\x53\x63\x35\x01\x01\xff");
        attendue.resize(342, 0);
        assert_eq!(decouverte(MacAddr::new(2, 0, 0, 0, 0, 10))[..], attendue);
    }

    #[test]
    fn chaque_serveur_affiche_une_fois_jusqu_au_bout_du_delai() {
        let mut requete = reponse(3, 2);
        requete[42] = 1;
        let mut vers_un_relais = reponse(3, 2);
        vers_un_relais[37] = 67;
        let mut sans_cookie = reponse(3, 2);
        sans_cookie[42 + 236] = 0;
        let mut trames = vec![requete, vers_un_relais, sans_cookie, reponse(3, 5), vec![0; 5]];
        trames.extend([reponse(1, 2), reponse(1, 2), reponse(2, 2), reponse(1, 2)]);
        // Un intrus qui prend l'IP du premier, une seconde IP sur la même machine, un serveur qui n'émet pas du port 67.
        let (mut intrus, mut autre_ip, mut autre_port) = (reponse(1, 2), reponse(1, 2), reponse(4, 2));
        (intrus[11], autre_ip[29], autre_port[35]) = (9, 9, 66);
        trames.extend([intrus, autre_ip, autre_port]);
        // Une offre coupée n'importe où avant son genre ne compte pas et n'arrête pas l'écoute.
        trames.extend((0..reponse(3, 2).len() - 2).map(|n| reponse(3, 2)[..n].to_vec()));

        let (debut, delai) = (Instant::now(), Duration::from_millis(50));
        let (resultat, affiche) = ecoute(trames, delai, io::ErrorKind::TimedOut);
        let attendus = [(1, 1), (2, 2), (9, 1), (1, 9), (4, 4)].map(|(mac, ip)| format!("02:00:00:00:00:0{mac}\t192.168.1.{ip}\n"));
        assert_eq!(affiche, attendus.concat());
        assert_eq!(resultat.unwrap(), 5);
        assert!(debut.elapsed() >= delai);
    }

    #[test]
    fn interface_eteinte_signalee_sans_attendre_le_delai() {
        let (debut, delai) = (Instant::now(), Duration::from_secs(10));
        let (resultat, affiche) = ecoute(vec![reponse(1, 2)], delai, io::ErrorKind::NetworkDown);
        assert_eq!(affiche, "02:00:00:00:00:01\t192.168.1.1\n");
        assert_eq!(resultat.unwrap_err().kind(), io::ErrorKind::NetworkDown);
        assert!(debut.elapsed() < delai);
    }
}
