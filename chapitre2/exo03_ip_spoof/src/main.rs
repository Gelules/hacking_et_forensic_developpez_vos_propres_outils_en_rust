// Port of Scapy IP spoofing script
// Crafts and sends a TCP SYN packet with a spoofed source IP
// Requires root/CAP_NET_RAW privileges

use pnet::datalink::{self, Channel::Ethernet, DataLinkSender, MacAddr};
use pnet::packet::ethernet::MutableEthernetPacket;
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::ipv4::{self, MutableIpv4Packet};
use pnet::packet::tcp::{self, MutableTcpPacket, TcpFlags};
use pnet::packet::Packet;
use std::env;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::net::Ipv4Addr;

fn trame_syn(
    src_mac: MacAddr,
    dst_mac: MacAddr,
    src_ip: Ipv4Addr,
    dst_ip: Ipv4Addr,
    src_port: u16,
    dst_port: u16,
) -> [u8; 54] {
    let mut eth_buf = [0u8; 54];
    let mut eth_packet = MutableEthernetPacket::new(&mut eth_buf).unwrap();
    eth_packet.set_ethertype(pnet::packet::ethernet::EtherTypes::Ipv4);
    eth_packet.set_destination(dst_mac);
    eth_packet.set_source(src_mac);

    let mut ip_buf = [0u8; 40];
    let mut ip_packet = MutableIpv4Packet::new(&mut ip_buf).unwrap();
    ip_packet.set_version(4);
    ip_packet.set_header_length(5);
    ip_packet.set_total_length(40);
    ip_packet.set_ttl(64);
    ip_packet.set_next_level_protocol(IpNextHeaderProtocols::Tcp);
    ip_packet.set_source(src_ip);
    ip_packet.set_destination(dst_ip);

    let mut tcp_buf = [0u8; 20];
    let mut tcp_packet = MutableTcpPacket::new(&mut tcp_buf).unwrap();
    tcp_packet.set_source(src_port);
    tcp_packet.set_destination(dst_port);
    tcp_packet.set_sequence(0);
    tcp_packet.set_data_offset(5);
    tcp_packet.set_flags(TcpFlags::SYN);
    tcp_packet.set_window(65535);
    let tcp_checksum = tcp::ipv4_checksum(&tcp_packet.to_immutable(), &src_ip, &dst_ip);
    tcp_packet.set_checksum(tcp_checksum);

    ip_packet.set_payload(tcp_packet.packet());
    let ip_checksum = ipv4::checksum(&ip_packet.to_immutable());
    ip_packet.set_checksum(ip_checksum);

    eth_packet.set_payload(ip_packet.packet());
    eth_buf
}

/// Lit `<ip_source_usurpée> <ip_cible> <port_cible> <mac_cible_ou_routeur>`.
fn lire(args: &[String]) -> (Ipv4Addr, Ipv4Addr, u16, MacAddr) {
    (
        args[0].parse().expect("Invalid source IP"),
        args[1].parse().expect("Invalid destination IP"),
        args[2].parse().expect("Port cible invalide"),
        args[3].parse().expect("Adresse MAC invalide"),
    )
}

fn envoyer(
    tx: &mut dyn DataLinkSender,
    src_mac: MacAddr,
    (src_ip, dst_ip, dst_port, dst_mac): (Ipv4Addr, Ipv4Addr, u16, MacAddr),
) {
    // Port source au hasard, comme RandShort() dans le livre.
    let src_port = RandomState::new().build_hasher().finish() as u16;
    let trame = trame_syn(src_mac, dst_mac, src_ip, dst_ip, src_port, dst_port);
    tx.send_to(&trame, None)
        .expect("Failed to send packet")
        .expect("Failed to send packet");

    println!("Spoofed TCP SYN sent: {src_ip}:{src_port} -> {dst_ip}:{dst_port} ({dst_mac})");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 6 {
        eprintln!("Usage: exo03_ip_spoof <interface> <ip_source_usurpée> <ip_cible> <port_cible> <mac_cible_ou_routeur>");
        std::process::exit(1);
    }

    let iface_name = &args[1];
    let parametres = lire(&args[2..]);

    let interfaces = datalink::interfaces();
    let interface = interfaces
        .into_iter()
        .find(|i| i.name == *iface_name)
        .unwrap_or_else(|| {
            eprintln!("Interface {iface_name} not found");
            std::process::exit(1);
        });

    let (mut tx, _rx) = match datalink::channel(&interface, Default::default()) {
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

    let src_mac = interface.mac.unwrap_or(MacAddr::zero());
    envoyer(&mut *tx, src_mac, parametres);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    /// Somme de la RFC 1071 : elle vaut 0 sur des données qui contiennent une somme juste.
    fn somme(donnees: &[u8]) -> u16 {
        let mut somme: u32 = donnees
            .chunks(2)
            .map(|mot| u32::from(u16::from_be_bytes([mot[0], mot[1]])))
            .sum();
        while somme > 0xffff {
            somme = (somme & 0xffff) + (somme >> 16);
        }
        !(somme as u16)
    }

    /// Remet chaque trame à la fonction, qui rend le résultat de l'envoi.
    struct FauxReseau<F>(F);

    impl<F: FnMut(&[u8]) -> io::Result<()> + Send> DataLinkSender for FauxReseau<F> {
        fn build_and_send(
            &mut self,
            _: usize,
            _: usize,
            _: &mut dyn FnMut(&mut [u8]),
        ) -> Option<io::Result<()>> {
            None
        }

        fn send_to(
            &mut self,
            trame: &[u8],
            _: Option<datalink::NetworkInterface>,
        ) -> Option<io::Result<()>> {
            Some((self.0)(trame))
        }
    }

    fn envoi(reseau: impl FnMut(&[u8]) -> io::Result<()> + Send) {
        let args = ["10.9.0.111", "10.9.0.2", "4000", "02:00:00:00:00:02"].map(String::from);
        let src_mac = MacAddr::new(2, 0, 0, 0, 0, 1);
        envoyer(&mut FauxReseau(reseau), src_mac, lire(&args));
    }

    #[test]
    #[should_panic(expected = "Failed to send packet")]
    fn echec_d_envoi_signale() {
        envoi(|_| Err(io::ErrorKind::NetworkDown.into()));
    }

    #[test]
    fn syn_usurpe_vers_la_mac_et_le_port_demandes() {
        let mut trames = Vec::new();
        for _ in 0..3 {
            envoi(|trame| {
                trames.push(trame.to_vec());
                Ok(())
            });
        }
        let (ethernet, paquet) = trames[0].split_at(14);
        assert_eq!(ethernet, [2, 0, 0, 0, 0, 2, 2, 0, 0, 0, 0, 1, 0x08, 0x00]);

        let (ip, tcp) = paquet.split_at(20);
        assert_eq!(ip[12..], [10, 9, 0, 111, 10, 9, 0, 2]);
        assert_eq!(somme(ip), 0);

        // Port source au hasard : trois tirages égaux ont une chance sur 4 milliards.
        assert!(trames.iter().any(|t| t[34..36] != tcp[..2]));
        assert_eq!(tcp[2..4], 4000u16.to_be_bytes());
        assert_eq!(tcp[13], 0x02);
        let pseudo_entete = [0, 6, 0, 20];
        assert_eq!(somme(&[&ip[12..], &pseudo_entete, tcp].concat()), 0);
    }
}
