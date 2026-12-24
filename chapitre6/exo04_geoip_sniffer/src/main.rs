// Nécessite root / CAP_NET_RAW.

use maxminddb::{path, MaxMindDbError, Reader};
use pnet::datalink::{self, Channel::Ethernet, ChannelType, Config, DataLinkReceiver, NetworkInterface};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket};
use pnet::packet::ipv4::Ipv4Packet;
use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::net::Ipv4Addr;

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

/// « ?? » pour une adresse sans pays dans la base, comme les adresses privées.
fn pays(base: &Reader<Vec<u8>>, ip: Ipv4Addr) -> Result<&str, MaxMindDbError> {
    Ok(base.lookup(ip.into())?.decode_path(&path!["country", "iso_code"])?.unwrap_or("??"))
}

/// Vrai si cette liaison n'a pas d'en-tête Ethernet : VPN, PPP, IPsec, tunnels.
///
/// `genre` : son type selon Linux. Ailleurs, il ne reste que le drapeau, que pnet ne remplit pas sous Windows.
fn sans_ethernet(genre: Option<&str>, point_a_point: bool) -> bool {
    // 1 : Ethernet ; 772 : la boucle locale, qui porte aussi cet en-tête.
    genre.map_or(point_a_point, |genre| !matches!(genre.trim(), "1" | "772"))
}

/// `sans_ethernet` : la trame commence par l'en-tête IP.
fn ecouter(
    rx: &mut dyn DataLinkReceiver,
    sans_ethernet: bool,
    base: &Reader<Vec<u8>>,
    sortie: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    loop {
        let trame = rx.next()?;
        let paquet = if sans_ethernet {
            trame
        } else {
            match EthernetPacket::new(trame) {
                Some(eth) if eth.get_ethertype() == EtherTypes::Ipv4 => &trame[EthernetPacket::minimum_packet_size()..],
                _ => continue,
            }
        };
        let Some(ip) = Ipv4Packet::new(paquet).filter(|ip| ip.get_version() == 4) else { continue };
        writeln!(sortie, "{}>>{}", pays(base, ip.get_source())?, pays(base, ip.get_destination())?)?;
    }
}

fn main() {
    let args: Vec<_> = env::args_os().collect();
    if args.len() < 3 {
        eprintln!("Usage: exo04_geoip_sniffer <interface> <GeoLite2-Country.mmdb>");
        std::process::exit(1);
    }
    let iface = interface_par_nom(&args[1].to_string_lossy());
    let base = Reader::open_readfile(&args[2]).unwrap_or_else(|e| {
        eprintln!("{}: {e}", args[2].display());
        std::process::exit(1);
    });

    let genre = fs::read_to_string(format!("/sys/class/net/{}/type", iface.name)).ok();
    let sans_ethernet = sans_ethernet(genre.as_deref(), iface.is_point_to_point());
    // 3 : tous les protocoles. Linux retire alors l'en-tête que certains tunnels, comme GRE, placent devant le paquet.
    let channel_type = if sans_ethernet { ChannelType::Layer3(3) } else { ChannelType::Layer2 };
    let (_tx, mut rx) = match datalink::channel(&iface, Config { channel_type, ..Default::default() }) {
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

    eprintln!("Capture sur {}, Ctrl-C pour arrêter…", iface.name);
    if let Err(e) = ecouter(&mut *rx, sans_ethernet, &base, &mut io::stdout()) {
        eprintln!("Capture interrompue sur {} (interface éteinte ?): {e}", iface.name);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Base MMDB : 0.0.0.0/1 en France, 128.0.0.0/2 en Allemagne, rien au-delà.
    fn base() -> Vec<u8> {
        let pays = |code: &[u8]| [b"\xe1\x47country\xe1\x48iso_code\x42", code].concat();
        let (france, allemagne) = (pays(b"FR"), pays(b"DE"));
        // Arbre de deux nœuds, chacun de deux branches sur 24 bits. 2 : aucune donnée ; 18 et plus : position des données.
        let position = 18 + france.len() as u8;
        [
            &[0, 0, 18, 0, 0, 1, 0, 0, position, 0, 0, 2][..],
            &[0; 16],
            &france,
            &allemagne,
            b"\xab\xcd\xefMaxMind.com\xe9",
            b"\x5bbinary_format_major_version\xa1\x02",
            b"\x5bbinary_format_minor_version\xa0",
            b"\x4bbuild_epoch\x00\x02",
            b"\x4ddatabase_type\x45Essai",
            b"\x4bdescription\xe0",
            b"\x4aip_version\xa1\x04",
            b"\x49languages\x00\x04",
            b"\x4anode_count\xc1\x02",
            b"\x4brecord_size\xa1\x18",
        ]
        .concat()
    }

    fn ipv4(source: [u8; 4], destination: [u8; 4]) -> Vec<u8> {
        [&[0x45, 0, 0, 20, 0, 0, 0, 0, 64, 17, 0, 0][..], &source, &destination].concat()
    }

    fn ethernet(type_: [u8; 2], contenu: Vec<u8>) -> Vec<u8> {
        [&[0; 12][..], &type_, &contenu].concat()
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

    #[track_caller]
    fn verifie(trames: Vec<Vec<u8>>, sans_ethernet: bool, base: Vec<u8>, affiche: &str, erreur: &str) {
        let mut rx = FauxReseau { trames: trames.into_iter(), courante: Vec::new() };
        let mut sortie = Vec::new();
        let resultat = ecouter(&mut rx, sans_ethernet, &Reader::from_source(base).unwrap(), &mut sortie);
        assert_eq!(String::from_utf8(sortie).unwrap(), affiche);
        let e = resultat.unwrap_err().to_string();
        assert!(e.contains(erreur), "{e}");
    }

    #[test]
    fn pays_de_chaque_paquet_ipv4_puis_coupure_signalee() {
        let arp = ethernet([8, 6], ipv4([1, 1, 1, 1], [1, 1, 1, 1]));
        let trames = vec![
            ethernet([8, 0], ipv4([1, 2, 3, 4], [130, 0, 0, 1])),
            arp,
            vec![0; 10],
            ethernet([8, 0], vec![0x45; 19]),
            ethernet([8, 0], ipv4([192, 168, 0, 1], [127, 255, 255, 255])),
        ];
        verifie(trames, false, base(), "FR>>DE\n??>>FR\n", "network down");
    }

    #[test]
    fn liaisons_sans_en_tete_ethernet() {
        // Ethernet, boucle locale, IPIP, GRE, WireGuard ou IPsec, puis type inconnu.
        for (genre, point_a_point, attendu) in [
            (Some("1\n"), true, false),
            (Some("772\n"), true, false),
            (Some("768\n"), false, true),
            (Some("778\n"), false, true),
            (Some("65534\n"), false, true),
            (None, true, true),
            (None, false, false),
        ] {
            assert_eq!(sans_ethernet(genre, point_a_point), attendu, "{genre:?}");
        }
    }

    #[test]
    fn tunnel_sans_en_tete_ethernet() {
        let mut ipv6 = ipv4([1, 1, 1, 1], [1, 1, 1, 1]);
        ipv6[0] = 0x60;
        verifie(vec![ipv6, ipv4([1, 2, 3, 4], [130, 0, 0, 1])], true, base(), "FR>>DE\n", "network down");
    }

    #[test]
    fn base_abimee_signalee() {
        // Le code du pays devient un nombre.
        let mut abimee = base();
        let position = abimee.windows(3).position(|o| o == b"\x42FR").unwrap();
        abimee[position] = 0xa2;
        verifie(vec![ethernet([8, 0], ipv4([1, 2, 3, 4], [130, 0, 0, 1]))], false, abimee, "", "string");
    }
}
