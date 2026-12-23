// Port of Scapy IP spoofing script
// Crafts and sends a TCP SYN packet with a spoofed source IP
// Requires root/CAP_NET_RAW privileges

use pnet::datalink::{self, Channel::Ethernet};
use pnet::packet::ethernet::MutableEthernetPacket;
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::ipv4::{self, MutableIpv4Packet};
use pnet::packet::tcp::{self, MutableTcpPacket, TcpFlags};
use pnet::packet::Packet;
use std::env;
use std::net::Ipv4Addr;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: exo03_ip_spoof <interface> <spoofed_src_ip> <dst_ip>");
        std::process::exit(1);
    }

    let iface_name = &args[1];
    let src_ip: Ipv4Addr = args[2].parse().expect("Invalid source IP");
    let dst_ip: Ipv4Addr = args[3].parse().expect("Invalid destination IP");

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

    let mut eth_buf = [0u8; 54];
    let mut eth_packet = MutableEthernetPacket::new(&mut eth_buf).unwrap();
    eth_packet.set_ethertype(pnet::packet::ethernet::EtherTypes::Ipv4);
    eth_packet.set_destination(pnet::datalink::MacAddr::broadcast());
    eth_packet.set_source(interface.mac.unwrap_or(pnet::datalink::MacAddr::zero()));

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
    tcp_packet.set_source(12345);
    tcp_packet.set_destination(80);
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

    let _ = tx.send_to(eth_packet.packet(), None)
        .expect("Failed to send packet");

    println!("Spoofed TCP SYN sent: {src_ip} -> {dst_ip}:80");
}
