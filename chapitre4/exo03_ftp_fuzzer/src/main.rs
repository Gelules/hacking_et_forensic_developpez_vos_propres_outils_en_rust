// Port of Script_final_ftp_fuzzing.py - FTP fuzzer
// Sends MKD, CWD, STOR commands with increasingly long arguments to find buffer overflows

use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn recv_line(reader: &mut BufReader<&TcpStream>) -> std::io::Result<String> {
    let mut line = String::new();
    reader.read_line(&mut line)?;
    Ok(line)
}

fn send_cmd(stream: &mut TcpStream, reader: &mut BufReader<&TcpStream>, cmd: &str) -> std::io::Result<String> {
    writeln!(stream, "{cmd}\r")?;
    recv_line(reader)
}

fn try_fuzz(host: &str, user: &str, pass: &str, cmd_name: &str, payload: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(format!("{host}:21"))?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok();
    let reader_stream = stream.try_clone()?;
    let mut reader = BufReader::new(&reader_stream);

    recv_line(&mut reader)?;
    send_cmd(&mut stream, &mut reader, &format!("USER {user}"))?;
    send_cmd(&mut stream, &mut reader, &format!("PASS {pass}"))?;
    let resp = send_cmd(&mut stream, &mut reader, &format!("{cmd_name} {payload}"))?;
    let _ = send_cmd(&mut stream, &mut reader, "QUIT");
    Ok(resp)
}

fn fuzz_command(host: &str, user: &str, pass: &str, cmd_name: &str) {
    println!("Fuzzing {cmd_name}...");
    for size in (100..=2000).step_by(100) {
        let payload = "A".repeat(size);
        match try_fuzz(host, user, pass, cmd_name, &payload) {
            Ok(resp) => println!("  {cmd_name} with {size} bytes: {}", resp.trim()),
            Err(e) => {
                println!("  CRASH at {size} bytes for {cmd_name}! ({e})");
                return;
            }
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: exo03_ftp_fuzzer <host> <user> <pass>");
        std::process::exit(1);
    }

    let host = &args[1];
    let user = &args[2];
    let pass = &args[3];

    for cmd in &["MKD", "CWD", "STOR"] {
        fuzz_command(host, user, pass, cmd);
    }

    println!("Fuzzing complete.");
}
