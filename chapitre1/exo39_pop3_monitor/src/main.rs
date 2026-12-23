use exo38_pop3_retrieve::{address, Pop3};
use mailparse::MailHeaderMap;
use std::env;
use std::error::Error;
use std::net::TcpStream;

fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let stream = TcpStream::connect(address(&args[1], 110))?;
    let mut pop = Pop3::login(stream, &args[2], &args[3])?;
    let stat = pop.command("STAT")?;
    let mut numbers = stat.split_whitespace().skip(1).map(str::parse::<usize>);
    let (Some(Ok(count)), Some(Ok(size))) = (numbers.next(), numbers.next()) else {
        return Err(format!("réponse à STAT illisible : {stat}").into());
    };
    println!("Nombre de mails: {count}");
    println!("Taille totale: {size}");
    let expected = args[4].to_lowercase();
    let mut unread = 0;
    for i in 1..=count {
        let (_, message) = pop.multiline(&format!("RETR {i}"))?;
        match mailparse::parse_headers(&message) {
            Ok((headers, _)) => {
                let from = headers.get_first_value("From").unwrap_or_default();
                if from.to_lowercase().contains(&expected) {
                    println!("Message URGENT de {from}");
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
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("Usage: {} <serveur_pop[:port]> <user> <pass> <email_attendu>", args[0]);
        std::process::exit(1);
    }
    if let Err(e) = run(&args) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}
