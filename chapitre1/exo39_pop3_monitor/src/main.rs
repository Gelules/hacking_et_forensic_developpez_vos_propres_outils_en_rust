use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn send_cmd(stream: &mut TcpStream, reader: &mut BufReader<TcpStream>, cmd: &str) -> String {
    write!(stream, "{cmd}\r\n").unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    line
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("Usage: {} <serveur_pop> <user> <pass> <email_attendu>", args[0]);
        std::process::exit(1);
    }
    let mut stream = TcpStream::connect(format!("{}:110", args[1])).unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    send_cmd(&mut stream, &mut reader, &format!("USER {}", args[2]));
    send_cmd(&mut stream, &mut reader, &format!("PASS {}", args[3]));
    let stat = send_cmd(&mut stream, &mut reader, "STAT");
    let count: usize = stat.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0);
    println!("Nombre de mails: {count}");
    for i in 1..=count {
        write!(stream, "RETR {i}\r\n").unwrap();
        let mut mail = String::new();
        loop {
            let mut l = String::new();
            reader.read_line(&mut l).unwrap();
            if l.trim() == "." { break; }
            mail.push_str(&l);
        }
        if mail.contains(&args[4]) {
            println!("Message URGENT de {}", args[4]);
        }
    }
    send_cmd(&mut stream, &mut reader, "QUIT");
}
