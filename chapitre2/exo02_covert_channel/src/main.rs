// Port of chap2_exo2.py - Covert channel via ICMP
// Sniffs ICMP packets and extracts hidden message from the IP Identification field
// Requires root/CAP_NET_RAW privileges

use pnet::datalink::{self, Channel::Ethernet, DataLinkReceiver};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket};
use pnet::packet::icmp::IcmpPacket;
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::ipv4::Ipv4Packet;
use pnet::packet::Packet;
use std::env;
use std::io::{self, Write};
use std::net::Ipv4Addr;

fn ecouter(
    rx: &mut dyn DataLinkReceiver,
    source: Ipv4Addr,
    sortie: &mut impl Write,
) -> io::Result<()> {
    loop {
        let eth = match EthernetPacket::new(rx.next()?) {
            Some(p) => p,
            None => continue,
        };
        if eth.get_ethertype() != EtherTypes::Ipv4 {
            continue;
        }
        let ipv4 = match Ipv4Packet::new(eth.payload()) {
            Some(p) => p,
            None => continue,
        };
        if ipv4.get_source() != source {
            continue;
        }
        if ipv4.get_next_level_protocol() != IpNextHeaderProtocols::Icmp {
            continue;
        }
        if IcmpPacket::new(ipv4.payload()).is_none() {
            continue;
        }
        let Ok(octet) = u8::try_from(ipv4.get_identification()) else {
            continue;
        };
        if ipv4.get_ttl() > 230 {
            return writeln!(sortie);
        }
        sortie.write_all(&[octet])?;
        sortie.flush()?;
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let (Some(iface_name), Some(source)) = (args.next(), args.next()) else {
        eprintln!("Usage: exo02_covert_channel <interface> <ip_source>");
        eprintln!("Affiche les octets que <ip_source> cache dans l'identifiant IP de ses paquets ICMP ; un paquet de TTL supérieur à 230 termine l'écoute");
        std::process::exit(1);
    };
    let source: Ipv4Addr = source.parse().expect("Adresse IPv4 source invalide");

    let interfaces = datalink::interfaces();
    let interface = interfaces
        .into_iter()
        .find(|i| i.name == iface_name)
        .unwrap_or_else(|| {
            eprintln!("Interface {iface_name} not found");
            std::process::exit(1);
        });

    let (_tx, mut rx) = match datalink::channel(&interface, Default::default()) {
        Ok(Ethernet(tx, rx)) => (tx, rx),
        Ok(_) => {
            eprintln!("Unsupported channel type");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("Failed to open channel: {e} (need root?)");
            std::process::exit(1);
        }
    };

    // Sur stderr : la sortie standard ne porte que les octets du message.
    eprintln!("Listening for ICMP packets on {iface_name}...");
    eprintln!("Hidden message characters will be extracted from IP ID field");

    if let Err(e) = ecouter(&mut *rx, source, &mut io::stdout().lock()) {
        eprintln!("Écoute interrompue sur {iface_name} (interface éteinte ?): {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::LineWriter;

    const ICMP: u8 = 1;
    const UDP: u8 = 17;
    const SOURCE: Ipv4Addr = Ipv4Addr::new(10, 7, 0, 2);
    const AUTRE: Ipv4Addr = Ipv4Addr::new(10, 7, 0, 3);

    fn trame(source: Ipv4Addr, protocole: u8, ttl: u8, id: u16) -> Vec<u8> {
        let mut trame = vec![0; 12];
        trame.extend([0x08, 0x00, 0x45, 0, 0, 28]);
        trame.extend(id.to_be_bytes());
        trame.extend([0, 0, ttl, protocole, 0, 0]);
        trame.extend(source.octets());
        trame.extend([10, 7, 0, 1, 8, 0, 0xf7, 0xff, 0, 0, 0, 0]);
        trame
    }

    /// Rend les trames une à une, puis une erreur sans fin, comme une interface éteinte.
    struct FauxReseau {
        trames: std::vec::IntoIter<Vec<u8>>,
        courante: Vec<u8>,
    }

    impl DataLinkReceiver for FauxReseau {
        fn next(&mut self) -> io::Result<&[u8]> {
            self.courante = self.trames.next().ok_or(io::ErrorKind::NetworkDown)?;
            Ok(&self.courante)
        }
    }

    /// LineWriter retient une ligne inachevée, comme la sortie standard : seul l'affiché est rendu.
    fn ecoute(trames: Vec<Vec<u8>>) -> (io::Result<()>, Vec<u8>) {
        let mut rx = FauxReseau {
            trames: trames.into_iter(),
            courante: Vec::new(),
        };
        let mut sortie = LineWriter::new(Vec::new());
        let resultat = ecouter(&mut rx, SOURCE, &mut sortie);
        (resultat, sortie.get_ref().clone())
    }

    #[test]
    fn message_exact_de_la_source_choisie_jusqu_au_paquet_de_fin() {
        let x = u16::from(b'X');
        let mut trames: Vec<_> = (0..=255).map(|id| trame(SOURCE, ICMP, 64, id)).collect();
        trames.push(trame(AUTRE, ICMP, 64, x));
        trames.push(trame(AUTRE, ICMP, 255, x));
        trames.push(trame(SOURCE, UDP, 64, x));
        trames.push(trame(SOURCE, ICMP, 64, 256 + x));
        trames.push(trame(SOURCE, ICMP, 231, x));
        trames.push(trame(SOURCE, ICMP, 64, x));

        let (resultat, affiche) = ecoute(trames);
        let mut attendu: Vec<u8> = (0..=255).collect();
        attendu.push(b'\n');
        assert_eq!(affiche, attendu);
        assert!(resultat.is_ok());
    }

    #[test]
    fn octets_affiches_des_reception_et_coupure_signalee() {
        let trames = b"abc".map(|c| trame(SOURCE, ICMP, 230, c.into())).to_vec();
        let (resultat, affiche) = ecoute(trames);
        assert_eq!(affiche, b"abc");
        assert_eq!(resultat.unwrap_err().kind(), io::ErrorKind::NetworkDown);
    }
}
