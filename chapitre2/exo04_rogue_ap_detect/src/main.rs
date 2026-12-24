// Détection de Rogue AP (p. 131-132)
// Envoie un DHCP Discover en broadcast et affiche chaque serveur DHCP
// qui répond (MAC + IP). Plus d'un serveur = point d'accès indésirable.
// Nécessite root / CAP_NET_RAW.

use pnet::datalink::{self, Channel::Ethernet, NetworkInterface};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket, MutableEthernetPacket};
use pnet::packet::ipv4::{Ipv4Packet, MutableIpv4Packet, checksum as ipv4_checksum};
use pnet::packet::udp::{MutableUdpPacket, UdpPacket};
use pnet::packet::Packet;
use pnet::util::MacAddr;
use std::env;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

// Opcodes et ports DHCP
const BOOTREQUEST: u8 = 1;
const BOOTREPLY: u8 = 2;
const DHCP_CLIENT_PORT: u16 = 68;
const DHCP_SERVER_PORT: u16 = 67;
const DHCP_MAGIC: [u8; 4] = [99, 130, 83, 99];
const DHCP_DISCOVER: u8 = 1;
const DHCP_OFFER: u8 = 2;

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

fn construire_dhcp_discover(mac: MacAddr) -> Vec<u8> {
    // BOOTP (236 octets) + magic cookie (4) + options DHCP
    let mut bootp = vec![0u8; 236 + 4 + 3 + 1]; // +3 option discover, +1 end
    bootp[0] = BOOTREQUEST; // op
    bootp[1] = 1;           // htype (Ethernet)
    bootp[2] = 6;           // hlen
    bootp[3] = 0;           // hops
    // xid (transaction id)
    bootp[4..8].copy_from_slice(&[0x39, 0x03, 0xF3, 0x26]);
    // chaddr (MAC client)
    bootp[28] = mac.0;
    bootp[29] = mac.1;
    bootp[30] = mac.2;
    bootp[31] = mac.3;
    bootp[32] = mac.4;
    bootp[33] = mac.5;
    // Magic cookie
    bootp[236..240].copy_from_slice(&DHCP_MAGIC);
    // Option 53: DHCP Message Type = Discover
    bootp[240] = 53;
    bootp[241] = 1;
    bootp[242] = DHCP_DISCOVER;
    // End
    bootp[243] = 255;
    bootp
}

fn construire_trame(mac: MacAddr, dhcp: &[u8]) -> Vec<u8> {
    let udp_len = 8 + dhcp.len();
    let ip_len = 20 + udp_len;
    let eth_len = 14 + ip_len;
    let mut buf = vec![0u8; eth_len];

    // Ethernet
    {
        let mut eth = MutableEthernetPacket::new(&mut buf).unwrap();
        eth.set_destination(MacAddr::broadcast());
        eth.set_source(mac);
        eth.set_ethertype(EtherTypes::Ipv4);
    }

    // IPv4
    {
        let mut ip = MutableIpv4Packet::new(&mut buf[14..14 + ip_len]).unwrap();
        ip.set_version(4);
        ip.set_header_length(5);
        ip.set_total_length(ip_len as u16);
        ip.set_ttl(128);
        ip.set_next_level_protocol(pnet::packet::ip::IpNextHeaderProtocols::Udp);
        ip.set_source(Ipv4Addr::UNSPECIFIED);
        ip.set_destination(Ipv4Addr::BROADCAST);
        let cksum = ipv4_checksum(&ip.to_immutable());
        ip.set_checksum(cksum);
    }

    // UDP
    {
        let udp_start = 14 + 20;
        let mut udp = MutableUdpPacket::new(&mut buf[udp_start..udp_start + udp_len]).unwrap();
        udp.set_source(DHCP_CLIENT_PORT);
        udp.set_destination(DHCP_SERVER_PORT);
        udp.set_length(udp_len as u16);
        // Checksum UDP optionnel en IPv4
    }

    // Payload DHCP
    buf[14 + 20 + 8..].copy_from_slice(dhcp);
    buf
}

fn main() {
    let iface_name = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: exo04_rogue_ap_detect <interface> [timeout_sec]");
        std::process::exit(1);
    });
    let timeout_sec: u64 = env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);

    let iface = interface_par_nom(&iface_name);
    let mac = iface.mac.unwrap_or_else(|| {
        eprintln!("Pas d'adresse MAC sur {iface_name}");
        std::process::exit(1);
    });

    let (mut tx, mut rx) = match datalink::channel(&iface, Default::default()) {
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

    let dhcp = construire_dhcp_discover(mac);
    let trame = construire_trame(mac, &dhcp);

    tx.send_to(&trame, None).unwrap().unwrap_or_else(|e| {
        eprintln!("Envoi : {e}");
        std::process::exit(1);
    });
    eprintln!("DHCP Discover envoyé sur {iface_name}, attente {timeout_sec}s…");

    let mut serveurs = Vec::new();
    let debut = Instant::now();

    while debut.elapsed() < Duration::from_secs(timeout_sec) {
        let paquet = match rx.next() {
            Ok(p) => p,
            Err(_) => continue,
        };
        let Some(eth) = EthernetPacket::new(paquet) else { continue };
        if eth.get_ethertype() != EtherTypes::Ipv4 { continue; }
        let Some(ip) = Ipv4Packet::new(eth.payload()) else { continue; };
        if ip.get_next_level_protocol() != pnet::packet::ip::IpNextHeaderProtocols::Udp { continue; }
        let Some(udp) = UdpPacket::new(ip.payload()) else { continue; };
        if udp.get_source() != DHCP_SERVER_PORT || udp.get_destination() != DHCP_CLIENT_PORT {
            continue;
        }
        let payload = udp.payload();
        if payload.len() < 240 { continue; }
        if payload[0] != BOOTREPLY { continue; }
        // Vérifier le magic cookie
        if payload[236..240] != DHCP_MAGIC { continue; }
        // Chercher l'option 53 (DHCP Offer)
        let mut i = 240;
        let mut est_offer = false;
        while i < payload.len() {
            if payload[i] == 255 { break; } // end
            if payload[i] == 0 { i += 1; continue; } // pad
            if i + 1 >= payload.len() { break; }
            let len = payload[i + 1] as usize;
            if payload[i] == 53 && len == 1 && i + 2 < payload.len() && payload[i + 2] == DHCP_OFFER {
                est_offer = true;
                break;
            }
            i += 2 + len;
        }
        if !est_offer { continue; }

        let mac_serveur = eth.get_source();
        let ip_serveur = ip.get_source();
        println!("{mac_serveur}\t{ip_serveur}");
        serveurs.push((mac_serveur, ip_serveur));
    }

    match serveurs.len() {
        0 => eprintln!("Aucun serveur DHCP n'a répondu."),
        1 => eprintln!("1 serveur DHCP trouvé — réseau normal."),
        n => eprintln!("{n} serveurs DHCP trouvés — Rogue AP possible !"),
    }
}
