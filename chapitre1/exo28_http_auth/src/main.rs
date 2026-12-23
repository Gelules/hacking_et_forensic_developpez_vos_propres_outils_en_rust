use reqwest::blocking::{Client, Response};
use reqwest::StatusCode;
use std::error::Error;
use std::io::{self, IsTerminal, Write};

/// Défi Basic d'une réponse 401, comme `Basic realm="Private"`.
fn basic_challenge(resp: &Response) -> Option<String> {
    if resp.status() != StatusCode::UNAUTHORIZED {
        return None;
    }
    let values = resp.headers().get_all("www-authenticate").iter();
    values
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
        .find(|value| value.to_lowercase().split(',').any(|challenge| challenge.trim_start().starts_with("basic ")))
}

fn ask(prompt: &str) -> Result<String, Box<dyn Error>> {
    eprint!("{prompt}");
    Ok(io::stdin().lines().next().ok_or("saisie interrompue")??)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, url] = args.as_slice() else {
        eprintln!("Usage: {} <url>", args[0]);
        std::process::exit(1);
    };
    // Par défaut, reqwest::blocking abandonne après 30 s
    let client = Client::builder().timeout(None).build()?;
    let mut resp = client.get(url).send()?;
    while let Some(challenge) = basic_challenge(&resp) {
        eprintln!("un login est requis sur {} ({challenge})", resp.url());
        let login = ask("Login : ")?;
        let password = if io::stdin().is_terminal() {
            rpassword::prompt_password("Mot de passe : ")?
        } else {
            ask("Mot de passe : ")?
        };
        resp = client.get(resp.url().clone()).basic_auth(login, Some(password)).send()?;
    }
    let mut resp = resp.error_for_status()?;
    let mut stdout = io::stdout();
    writeln!(stdout, "Status: {}\nURL finale: {}", resp.status(), resp.url())?;
    for (name, value) in resp.headers() {
        write!(stdout, "{name} = ")?;
        stdout.write_all(value.as_bytes())?;
        writeln!(stdout)?;
    }
    writeln!(stdout)?;
    resp.copy_to(&mut stdout)?;
    writeln!(stdout)?;
    Ok(())
}
