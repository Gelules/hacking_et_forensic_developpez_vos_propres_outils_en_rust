// Port of chap2_exo2.py - Covert channel via ICMP
// Sniffs ICMP packets and extracts hidden message from the IP Identification field
// Requires root/CAP_NET_RAW privileges

use pnet::datalink::{self, Channel::Ethernet};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket};
use pnet::packet::icmp::IcmpPacket;
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::ipv4::Ipv4Packet;
use pnet::packet::Packet;
use std::env;

fn main() {
    let iface_name = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: exo02_covert_channel <interface>");
        eprintln!("Listens for ICMP packets and extracts hidden ASCII from IP ID field");
        std::process::exit(1);
    });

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

    println!("Listening for ICMP packets on {iface_name}...");
    println!("Hidden message characters will be extracted from IP ID field");

    let mut message = String::new();
    loop {
        match rx.next() {
            Ok(frame) => {
                let eth = match EthernetPacket::new(frame) {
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
                if ipv4.get_next_level_protocol() != IpNextHeaderProtocols::Icmp {
                    continue;
                }
                if IcmpPacket::new(ipv4.payload()).is_none() {
                    continue;
                }
                let id = ipv4.get_identification();
                if id > 0 && id < 128 {
                    let ch = id as u8 as char;
                    print!("{ch}");
                    message.push(ch);
                    if ch == '\n' {
                        println!("Message so far: {message}");
                    }
                }
            }
            Err(e) => eprintln!("Error receiving packet: {e}"),
        }
    }
}
