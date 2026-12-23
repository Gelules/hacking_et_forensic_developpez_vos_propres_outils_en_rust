use exo38_pop3_retrieve::{address, Pop3};
use std::env;
use std::error::Error;
use std::io::{self, Write};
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
    for i in 1..=count {
        let (status, message) = pop.multiline(&format!("RETR {i}"))?;
        println!("{status}");
        io::stdout().write_all(&message)?;
        println!("{} octets", message.len());
    }
    // tout est déjà lu : l'échec de QUIT, ignoré aussi par poplib, ne change rien
    pop.command("QUIT").ok();
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <serveur_pop[:port]> <user> <pass>", args[0]);
        std::process::exit(1);
    }
    if let Err(e) = run(&args) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}
