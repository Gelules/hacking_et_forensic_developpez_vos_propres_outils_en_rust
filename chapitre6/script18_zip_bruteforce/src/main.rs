use std::env;
use std::fs::File;
use std::io::{self, Write};
use zip::result::ZipError;

fn main() {
    let args: Vec<_> = env::args_os().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <fichier.zip> <dictionnaire>", args[0].display());
        std::process::exit(1);
    }
    let passwords = std::fs::read(&args[2]).unwrap_or_else(|e| {
        eprintln!("{}: {e}", args[2].display());
        std::process::exit(1);
    });
    let mut archive = File::open(&args[1]).map_err(Into::into).and_then(zip::ZipArchive::new).unwrap_or_else(|e| {
        eprintln!("{}: {e}", args[1].display());
        std::process::exit(1);
    });
    // En clair, une entrée s'ouvre avec n'importe quel mot ; vide, son CRC n'écarte pas un mauvais mot.
    let cible = (0..archive.len()).find(|&i| archive.by_index_raw(i).is_ok_and(|e| e.encrypted() && e.size() > 0));
    let Some(cible) = cible else {
        eprintln!("{}: aucune entrée chiffrée et non vide", args[1].display());
        std::process::exit(1);
    };
    eprintln!("Entrée essayée : {}", archive.name_for_index(cible).unwrap().unwrap());
    for password in passwords.split(|&b| b == b'\n') {
        let password = password.strip_suffix(b"\r").unwrap_or(password);
        match archive.by_index_decrypt(cible, password).and_then(|mut e| Ok(io::copy(&mut e, &mut io::sink())?)) {
            Ok(_) => {
                io::stdout().write_all(&["password trouvé: ".as_bytes(), password, b"\n"].concat()).unwrap();
                return;
            }
            // Compression inconnue de la crate : même le bon mot ne pourrait pas être vérifié.
            Err(ZipError::Io(e)) if e.kind() == io::ErrorKind::Unsupported => {
                eprintln!("{e}");
                std::process::exit(1);
            }
            Err(_) => {}
        }
    }
    eprintln!("Mot de passe non trouvé");
    std::process::exit(1);
}
