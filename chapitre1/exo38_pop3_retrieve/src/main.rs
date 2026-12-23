use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn read_response(reader: &mut BufReader<TcpStream>) -> String {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    line
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <serveur_pop> <user> <pass>", args[0]);
        std::process::exit(1);
    }
    let mut stream = TcpStream::connect(format!("{}:110", args[1])).unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    println!("{}", read_response(&mut reader));
    write!(stream, "USER {}\r\n", args[2]).unwrap();
    println!("{}", read_response(&mut reader));
    write!(stream, "PASS {}\r\n", args[3]).unwrap();
    println!("{}", read_response(&mut reader));
    write!(stream, "STAT\r\n").unwrap();
    let stat = read_response(&mut reader);
    println!("Stat: {stat}");
    write!(stream, "QUIT\r\n").unwrap();
    println!("{}", read_response(&mut reader));
}
