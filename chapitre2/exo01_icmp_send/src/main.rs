// Port of chap2_exo1.py - Send ICMP echo request (like Scapy's send(IP(dst=...)/ICMP()))
// Requires root/CAP_NET_RAW privileges

use pnet::packet::icmp::echo_request::{EchoRequestPacket, MutableEchoRequestPacket};
use pnet::packet::icmp::IcmpTypes;
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::Packet;
use pnet::transport::{transport_channel, TransportChannelType::Layer4, TransportProtocol::Ipv4};
use pnet::util;
use std::env;
use std::io;
use std::net::{IpAddr, ToSocketAddrs};

fn adresse_ipv4(hote: &str) -> io::Result<IpAddr> {
    (hote, 0)
        .to_socket_addrs()?
        .map(|adresse| adresse.ip())
        .find(IpAddr::is_ipv4)
        .ok_or_else(|| io::Error::other("aucune adresse IPv4"))
}

fn demande_echo() -> [u8; 64] {
    let mut buf = [0u8; 64];
    let mut packet = MutableEchoRequestPacket::new(&mut buf).unwrap();
    packet.set_icmp_type(IcmpTypes::EchoRequest);
    packet.set_identifier(0x1234);
    packet.set_sequence_number(1);
    packet.set_payload(&[0u8; 56]);
    let checksum = util::checksum(packet.packet(), 1);
    packet.set_checksum(checksum);
    buf
}

fn main() {
    let hote = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: exo01_icmp_send <hôte>");
        std::process::exit(1);
    });
    let dst = adresse_ipv4(&hote).unwrap_or_else(|e| {
        eprintln!("Destination {hote} inutilisable: {e}");
        std::process::exit(1);
    });

    let protocol = Layer4(Ipv4(IpNextHeaderProtocols::Icmp));
    let (mut tx, _rx) = transport_channel(1024, protocol).expect("Failed to open transport channel (need root?)");

    tx.send_to(EchoRequestPacket::new(&demande_echo()).unwrap(), dst)
        .expect("Failed to send ICMP packet");
    println!("ICMP echo request sent to {dst}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nom_ou_adresse_ipv4() {
        for hote in ["localhost", "127.0.0.1"] {
            assert_eq!(
                adresse_ipv4(hote).unwrap().to_string(),
                "127.0.0.1",
                "{hote}"
            );
        }
    }

    #[test]
    fn adresse_ipv6_refusee() {
        assert!(adresse_ipv4("::1").is_err());
    }

    #[test]
    fn demande_de_somme_juste() {
        // Type 8, code 0 ; 0xe5ca est le complément de 0x0800 + 0x1234 + 0x0001.
        let entete = [8, 0, 0xe5, 0xca, 0x12, 0x34, 0, 1];
        assert_eq!(demande_echo()[..8], entete);
    }
}
