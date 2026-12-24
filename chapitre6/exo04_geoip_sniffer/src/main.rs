// Géolocalisation d'adresses IP (p. 243)
// Capture les paquets IP et affiche le pays source et destination
// via une base GeoLite2-Country (MaxMind, format .mmdb).
// Nécessite root / CAP_NET_RAW.
//
// Télécharger la base :
//   https://dev.maxmind.com/geoip/geolite2-free-geolocation-data
//   (fichier GeoLite2-Country.mmdb, compte gratuit requis)

use maxminddb::{geoip2, Reader};
use pnet::datalink::{self, Channel::Ethernet, NetworkInterface};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket};
use pnet::packet::ipv4::Ipv4Packet;
use pnet::packet::Packet;
use std::env;
use std::net::IpAddr;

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

fn pays(reader: &Reader<Vec<u8>>, ip: IpAddr) -> String {
    reader
        .lookup::<geoip2::Country>(ip)
        .ok()
        .and_then(|r| r.country)
        .and_then(|c| c.iso_code)
        .unwrap_or("??")
        .to_string()
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <interface> <GeoLite2-Country.mmdb>", args[0]);
        std::process::exit(1);
    }
    let iface = interface_par_nom(&args[1]);
    let reader = Reader::open_readfile(&args[2]).unwrap_or_else(|e| {
        eprintln!("{}: {e}", args[2]);
        std::process::exit(1);
    });

    let (_tx, mut rx) = match datalink::channel(&iface, Default::default()) {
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

    eprintln!("Capture sur {}, Ctrl-C pour arrêter…", args[1]);
    loop {
        let paquet = match rx.next() {
            Ok(p) => p,
            Err(_) => continue,
        };
        let Some(eth) = EthernetPacket::new(paquet) else { continue };
        if eth.get_ethertype() != EtherTypes::Ipv4 { continue; }
        let Some(ip) = Ipv4Packet::new(eth.payload()) else { continue; };

        let src = IpAddr::V4(ip.get_source());
        let dst = IpAddr::V4(ip.get_destination());
        let src_co = pays(&reader, src);
        let dst_co = pays(&reader, dst);

        println!("{src_co}>>{dst_co}");
    }
}
