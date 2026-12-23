use exo38_pop3_retrieve::{connect, Pop3};
use mailparse::MailHeaderMap;
use native_tls::TlsConnector;
use std::error::Error;
use std::path::Path;
use std::{env, fs};

fn run(args: &[String], file: &Path) -> Result<(), Box<dyn Error>> {
    let keywords = fs::read(file).map_err(|e| format!("{} : {e}", file.display()))?;
    // en Latin-1 s'il n'est pas en UTF-8, et sans la marque U+FEFF de certains éditeurs : aucun mot n'est perdu
    let keywords: Vec<String> = String::from_utf8(keywords)
        .unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect())
        .trim_start_matches('\u{feff}')
        .lines().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).collect();
    let (host, stream) = connect(&args[1], 995)?;
    let stream = TlsConnector::new()?.connect(host, stream)?;
    let mut pop = Pop3::login(stream, &args[2], &args[3])?;
    let (_, list) = pop.multiline("LIST")?;
    let count = list.split_inclusive(|&b| b == b'\n').count();
    let mut unread = 0;
    for i in 1..=count {
        let (_, message) = pop.multiline(&format!("RETR {i}"))?;
        match mailparse::parse_headers(&message) {
            Ok((headers, _)) => {
                let subject = headers.get_first_value("Subject").unwrap_or_default();
                let lowercase = subject.to_lowercase();
                if keywords.iter().any(|kw| lowercase.contains(kw)) {
                    println!("{subject}");
                }
            }
            Err(e) => {
                eprintln!("Message {i}, en-têtes illisibles : {e}");
                unread += 1;
            }
        }
    }
    // tout est déjà lu : l'échec de QUIT, ignoré aussi par poplib, ne change rien
    pop.command("QUIT").ok();
    if unread > 0 {
        return Err(format!("{unread} message(s) non vérifié(s)").into());
    }
    Ok(())
}

fn main() {
    // un nom de fichier peut ne pas être en UTF-8, ce que env::args() refuse
    let args: Vec<String> = env::args().take(4).collect();
    let Some(file) = env::args_os().nth(4) else {
        eprintln!("Usage: {} <serveur[:port]> <user> <pass> <mots_recherche.txt>", args[0]);
        eprintln!("POP3 sur TLS, port 995 par défaut. Le certificat est vérifié, contrairement au livre :");
        eprintln!("s'il est autosigné, donner son fichier PEM dans la variable SSL_CERT_FILE.");
        std::process::exit(1);
    };
    if let Err(e) = run(&args, Path::new(&file)) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}
