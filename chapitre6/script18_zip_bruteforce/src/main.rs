use std::env;
use std::fs::File;
use std::io::Read;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <fichier.zip> <dictionnaire>", args[0]);
        std::process::exit(1);
    }
    let passwords = std::fs::read_to_string(&args[2]).unwrap();
    for password in passwords.lines() {
        let password = password.trim();
        let f = File::open(&args[1]).unwrap();
        let mut archive = zip::ZipArchive::new(f).unwrap();
        let mut success = true;
        for i in 0..archive.len() {
            match archive.by_index_decrypt(i, password.as_bytes()) {
                Ok(mut entry) => {
                    let mut buf = Vec::new();
                    if entry.read_to_end(&mut buf).is_err() {
                        success = false;
                        break;
                    }
                }
                Err(_) => { success = false; break; }
            }
        }
        if success {
            println!("password trouvé: {password}");
            return;
        }
    }
    println!("Mot de passe non trouvé");
}
