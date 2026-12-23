use std::env;
use trust_dns_resolver::Resolver;
use trust_dns_resolver::config::*;

fn main() {
    let host = env::args().nth(1).unwrap_or_else(|| "www.google.com".into());
    let resolver = Resolver::new(ResolverConfig::default(), ResolverOpts::default()).unwrap();
    match resolver.lookup_ip(&host) {
        Ok(response) => {
            for ip in response.iter() {
                println!("{host} -> {ip}");
            }
        }
        Err(e) => eprintln!("Erreur DNS: {e}"),
    }
}
