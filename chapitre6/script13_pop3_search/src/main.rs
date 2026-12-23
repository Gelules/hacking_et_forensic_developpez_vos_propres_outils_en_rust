use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("Usage: {} <serveur> <user> <pass> <mots_recherche.txt>", args[0]);
        std::process::exit(1);
    }
    let keywords: Vec<String> = std::fs::read_to_string(&args[4]).unwrap()
        .lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    let mut stream = TcpStream::connect(format!("{}:110", args[1])).unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    write!(stream, "USER {}\r\n", args[2]).unwrap();
    line.clear(); reader.read_line(&mut line).unwrap();
    write!(stream, "PASS {}\r\n", args[3]).unwrap();
    line.clear(); reader.read_line(&mut line).unwrap();
    write!(stream, "LIST\r\n").unwrap();
    line.clear(); reader.read_line(&mut line).unwrap();
    let mut count = 0;
    loop {
        line.clear(); reader.read_line(&mut line).unwrap();
        if line.trim() == "." { break; }
        count += 1;
    }
    for i in 1..=count {
        write!(stream, "RETR {i}\r\n").unwrap();
        let mut mail = String::new();
        loop {
            line.clear(); reader.read_line(&mut line).unwrap();
            if line.trim() == "." { break; }
            mail.push_str(&line);
        }
        for kw in &keywords {
            if mail.to_lowercase().contains(&kw.to_lowercase()) {
                let subject = mail.lines()
                    .find(|l| l.to_lowercase().starts_with("subject:"))
                    .unwrap_or("(pas de sujet)");
                println!("{subject}");
                break;
            }
        }
    }
    write!(stream, "QUIT\r\n").unwrap();
}
