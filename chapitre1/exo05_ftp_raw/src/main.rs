use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn main() {
    let mut stream = TcpStream::connect("ftp.gnu.org:21").expect("Connexion impossible");
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    println!("{line}");
    stream.write_all(b"USER anonymous\r\n").unwrap();
    line.clear();
    reader.read_line(&mut line).unwrap();
    println!("{line}");
    stream.write_all(b"QUIT\r\n").unwrap();
}
