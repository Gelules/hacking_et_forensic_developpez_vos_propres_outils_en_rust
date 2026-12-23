// Port of chap2_exo1.py - Send ICMP echo request (like Scapy's send(IP(dst=...)/ICMP()))
// Requires root/CAP_NET_RAW privileges

use pnet::packet::icmp::echo_request::MutableEchoRequestPacket;
use pnet::packet::icmp::IcmpTypes;
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::Packet;
use pnet::transport::{transport_channel, TransportChannelType::Layer4, TransportProtocol::Ipv4};
use pnet::util;
use std::env;
use std::net::IpAddr;

fn main() {
    let dst: IpAddr = env::args()
        .nth(1)
        .unwrap_or_else(|| {
            eprintln!("Usage: exo01_icmp_send <destination_ip>");
            std::process::exit(1);
        })
        .parse()
        .expect("Invalid IP address");

    let protocol = Layer4(Ipv4(IpNextHeaderProtocols::Icmp));
    let (mut tx, _rx) = transport_channel(1024, protocol).expect("Failed to open transport channel (need root?)");

    let mut buf = [0u8; 64];
    let mut packet = MutableEchoRequestPacket::new(&mut buf).unwrap();
    packet.set_icmp_type(IcmpTypes::EchoRequest);
    packet.set_identifier(0x1234);
    packet.set_sequence_number(1);
    packet.set_payload(&[0u8; 56]);
    let checksum = util::checksum(packet.packet(), 1);
    packet.set_checksum(checksum);

    tx.send_to(packet, dst).expect("Failed to send ICMP packet");
    println!("ICMP echo request sent to {dst}");
}
