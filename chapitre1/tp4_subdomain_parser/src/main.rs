use regex::Regex;
use std::collections::HashSet;
use std::env;

fn main() {
    let url = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: tp4_subdomain_parser <url>");
        std::process::exit(1);
    });
    let body = reqwest::blocking::get(&url).unwrap().text().unwrap();
    let domain = url.replace("http://", "").replace("https://", "");
    let domain = domain.split('/').next().unwrap();
    let pattern = format!(r"[a-zA-Z0-9\-]+\.{}", regex::escape(domain));
    let re = Regex::new(&pattern).unwrap();
    let mut found: HashSet<String> = HashSet::new();
    for cap in re.find_iter(&body) {
        found.insert(cap.as_str().to_lowercase());
    }
    println!("Sous-domaines trouvés pour {domain}:");
    for sub in &found {
        println!("  {sub}");
    }
}
