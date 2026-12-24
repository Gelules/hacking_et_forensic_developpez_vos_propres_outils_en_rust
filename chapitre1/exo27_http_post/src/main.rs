use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, query] = args.as_slice() else {
        eprintln!("Usage: {} <requête>", args[0]);
        std::process::exit(1);
    };
    let client = reqwest::blocking::Client::new();
    let resp = client.post("http://fr.search.yahoo.com/search").form(&[("p", query)]).send()?;
    // copy_to() attend chaque bloc 30 s au plus ; bytes() n'accorderait que 30 s à la page entière
    let mut page = Vec::new();
    resp.error_for_status()?.copy_to(&mut page)?;
    std::fs::write("resultat.html", page)?;
    Ok(())
}
