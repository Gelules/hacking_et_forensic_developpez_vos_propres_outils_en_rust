use std::env;
use std::fs;
use std::io::Cursor;
use suppaftp::FtpStream;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("Usage: {} <serveur> <user> <pass> <fichier>", args[0]);
        std::process::exit(1);
    }
    let mut ftp = FtpStream::connect(format!("{}:21", args[1])).unwrap();
    ftp.login(&args[2], &args[3]).unwrap();
    let content = fs::read(&args[4]).unwrap();
    let mut reader = Cursor::new(content);
    ftp.put_file(&args[4], &mut reader).unwrap();
    println!("Fichier {} uploadé", args[4]);
    ftp.quit().unwrap();
}
