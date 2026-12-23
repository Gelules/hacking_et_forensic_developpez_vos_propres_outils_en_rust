use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, query] = args.as_slice() else {
        eprintln!("Usage: {} <requête>", args[0]);
        std::process::exit(1);
    };
    // Par défaut, reqwest::blocking abandonne après 30 s
    let client = reqwest::blocking::Client::builder().timeout(None).build()?;
    let resp = client.post("http://fr.search.yahoo.com/search").form(&[("p", query)]).send()?;
    std::fs::write("resultat.html", resp.error_for_status()?.bytes()?)?;
    Ok(())
}
