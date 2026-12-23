use regex::Regex;
use std::collections::BTreeSet;
use std::env;
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let url = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: tp4_subdomain_parser <url>");
        std::process::exit(1);
    });
    let url = reqwest::Url::parse(&url)?;
    let host = url.host_str().ok_or("URL sans nom d'hôte")?;
    // Comme dans le livre, www.icq.com donne icq.com ; bbc.co.uk et www.com restent entiers.
    let domain = match host.strip_prefix("www.") {
        Some(parent) if parent.contains('.') => parent,
        _ => host,
    };
    let body = reqwest::blocking::get(url.clone())?
        .error_for_status()?
        .text()?;

    // Après « % » ou « \ », le début du nom est un caractère encodé : %2Fwww donnerait « 2fwww ».
    // Les points et tirets de « domain=.icq.com » ou « sur...icq.com » ne font pas partie du nom.
    let re = Regex::new(r"(?:^|[^\w.%\\-]|\.\.)[.-]*((?:[\w-]+\.)+[\w-]*\w)")?;
    let suffixe = format!(".{domain}");
    let www = format!("www.{domain}");
    let found: BTreeSet<String> = re
        .captures_iter(&body)
        // Url met le nom en minuscules, et ses accents sous la même forme encodée que `domain`.
        .filter_map(|cap| reqwest::Url::parse(&format!("http://{}", &cap[1])).ok())
        .filter_map(|url| url.host_str().map(String::from))
        .filter(|nom| nom.ends_with(&suffixe) && *nom != www)
        .collect();
    println!("Sous-domaines trouvés pour {domain} (hors www):");
    for sub in &found {
        println!("  {sub}");
    }
    Ok(())
}
