// Port of script_commande_ftp.py - FTP command test
// Connects, authenticates, sends PWD command, and disconnects

use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn recv_line(reader: &mut BufReader<&TcpStream>) -> String {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap_or(0);
    print!("{line}");
    line
}

fn send_cmd(stream: &mut TcpStream, reader: &mut BufReader<&TcpStream>, cmd: &str) -> String {
    writeln!(stream, "{cmd}\r").unwrap();
    recv_line(reader)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: exo02_ftp_command_test <host> <user> <pass>");
        std::process::exit(1);
    }

    let host = &args[1];
    let user = &args[2];
    let pass = &args[3];

    let mut stream = TcpStream::connect(format!("{host}:21")).expect("Connection failed");
    let reader_stream = stream.try_clone().unwrap();
    let mut reader = BufReader::new(&reader_stream);

    recv_line(&mut reader);
    send_cmd(&mut stream, &mut reader, &format!("USER {user}"));
    send_cmd(&mut stream, &mut reader, &format!("PASS {pass}"));
    send_cmd(&mut stream, &mut reader, "PWD");
    send_cmd(&mut stream, &mut reader, "QUIT");

    println!("FTP command test complete.");
}
