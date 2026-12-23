use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let mut lines = std::io::stdin().lines();
    let mut ask = |prompt: &str| -> Result<String, Box<dyn Error>> {
        println!("{prompt}");
        Ok(lines.next().ok_or("saisie interrompue")??)
    };
    let url = ask("donnez l'URL")?;
    let variable = ask("donnez la variable")?;
    let data = ask("donnez la donnée")?;
    let query = form_urlencoded::Serializer::new(String::new()).append_pair(&variable, &data).finish();
    println!("on utilise l'URL {url}?{query}");
    Ok(())
}
