use std::env;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

fn main() {
    let host = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: tp1_port_scanner <host>");
        std::process::exit(1);
    });
    let ports = [21, 22, 25, 53, 80, 139, 443, 1080, 3128, 8080, 8081];
    for port in ports {
        if let Ok(mut addrs) = (host.as_str(), port).to_socket_addrs() {
            if let Some(addr) = addrs.next() {
                match TcpStream::connect_timeout(&addr, Duration::from_secs(1)) {
                    Ok(_) => println!("[+] Port {port} ouvert"),
                    Err(_) => println!("[-] Port {port} fermé"),
                }
            }
        }
    }
}
