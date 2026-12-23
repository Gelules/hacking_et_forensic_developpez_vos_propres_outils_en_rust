use md5::{Md5, Digest};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::{env, fs};

/// Demande au service s'il connaît cette empreinte ; toute autre réponse qu'un verdict est une erreur.
fn infecte(service: &str, hash: &str) -> io::Result<bool> {
    let mut stream = TcpStream::connect(service)?;
    stream.write_all(format!("{hash}\r\n").as_bytes())?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    // Un verdict répète l'empreinte, puis donne un horodatage et un taux de détection, ou NO_DATA.
    let verdict = response.lines().find(|l| l.starts_with(hash)).unwrap_or_default();
    match verdict.split_whitespace().collect::<Vec<_>>()[..] {
        [_, _, "NO_DATA"] => Ok(false),
        [_, _, taux] if taux.parse::<u8>().is_ok() => Ok(true),
        _ => Err(io::Error::other(format!("réponse inexploitable {response:?}"))),
    }
}

/// Rend faux si un fichier ou un dossier n'a pas pu être vérifié.
fn scan_dir(dir: &Path, service: &str) -> bool {
    let entries = match fs::read_dir(dir).and_then(|entries| entries.collect::<io::Result<Vec<_>>>()) {
        Ok(entries) => entries,
        Err(e) => { eprintln!("{}: non vérifié: {e}", dir.display()); return false; }
    };
    let mut complet = true;
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            // Un lien vers un dossier n'est pas suivi, comme avec os.walk.
            if !path.is_symlink() { complet &= scan_dir(&path, service); }
            continue;
        }
        let verdict = fs::metadata(&path).and_then(|m| {
            // Lire un tube nommé ou un périphérique pourrait ne jamais finir.
            if !m.is_file() { return Err(io::Error::other("pas un fichier ordinaire")); }
            let hash = hex::encode(Md5::digest(fs::read(&path)?));
            println!("demande pour {}", path.display());
            infecte(service, &hash)
        });
        match verdict {
            Ok(true) => println!("<INFECTED>:{}", path.display()),
            Ok(false) => {}
            Err(e) => { eprintln!("{}: non vérifié: {e}", path.display()); complet = false; }
        }
    }
    complet
}

fn main() {
    let dir = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script07_hash_scanner <dossier>");
        eprintln!("L'empreinte MD5 de chaque fichier est envoyée, en clair, à hash.cymru.com, un service tiers.");
        std::process::exit(1);
    });
    if !scan_dir(Path::new(&dir), "hash.cymru.com:43") { std::process::exit(1); }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::thread;

    const MALWARE: &str = "0bfb00570a6934d68b1346b511290e48";
    const MD5_BONJOUR: &str = "f02368945726d5fc2a14eb576f7276c0";
    const MD5_AUTRE: &str = "c8f538f1ccb2a7dd2ecaece30f35bc0a";

    /// Faux hash.cymru.com sur un port libre : rend son adresse et la liste des demandes reçues.
    fn faux_service(repond: fn(&str) -> String) -> (String, Arc<Mutex<Vec<String>>>) {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = ecoute.local_addr().unwrap().to_string();
        let demandes = Arc::new(Mutex::new(Vec::new()));
        let journal = demandes.clone();
        thread::spawn(move || for client in ecoute.incoming() {
            let mut client = client.unwrap();
            let mut ligne = String::new();
            BufReader::new(&client).read_line(&mut ligne).unwrap();
            let reponse = repond(ligne.trim_end());
            journal.lock().unwrap().push(ligne);
            client.write_all(reponse.as_bytes()).unwrap();
        });
        (adresse, demandes)
    }

    fn normal(hash: &str) -> String {
        format!("{hash} 1258054790 {}\n", if hash == MALWARE { "83" } else { "NO_DATA" })
    }

    fn dossier(nom: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("script07_{nom}_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn verdict_selon_la_reponse() {
        let (adresse, demandes) = faux_service(normal);
        assert!(infecte(&adresse, MALWARE).unwrap());
        assert!(!infecte(&adresse, MD5_BONJOUR).unwrap());
        assert_eq!(*demandes.lock().unwrap(), [MALWARE, MD5_BONJOUR].map(|h| format!("{h}\r\n")));
    }

    #[test]
    fn pas_de_verdict_sans_reponse_exploitable() {
        for (cas, repond) in [
            ("vide", (|_| String::new()) as fn(&str) -> String),
            ("message d'erreur", |_| "Error: too many queries, try again later\n".into()),
            ("erreur citant l'empreinte", |hash| format!("Error: {hash} 42\n")),
            ("coupée après l'horodatage", |hash| format!("{hash} 1258054790 ")),
            ("coupée dans NO_DATA", |hash| format!("{hash} 1258054790 NO_DA")),
        ] {
            assert!(infecte(&faux_service(repond).0, MALWARE).is_err(), "{cas}");
        }
        // Fermer sans avoir lu la demande reçue fait envoyer un RST.
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = ecoute.local_addr().unwrap().to_string();
        thread::spawn(move || {
            let (client, _) = ecoute.accept().unwrap();
            while client.peek(&mut [0; 64]).unwrap() < MALWARE.len() + 2 {}
        });
        assert!(infecte(&adresse, MALWARE).is_err(), "connexion coupée");
    }

    #[test]
    fn liens_vers_des_dossiers_non_suivis() {
        let dir = dossier("liens");
        fs::create_dir_all(dir.join("prive")).unwrap();
        fs::write(dir.join("prive/secret.doc"), "secret").unwrap();
        let scan = dir.join("scan");
        fs::create_dir_all(scan.join("sous")).unwrap();
        fs::write(scan.join("a.txt"), "bonjour").unwrap();
        fs::write(scan.join("sous/b.txt"), "autre").unwrap();
        symlink("../prive", scan.join("raccourci")).unwrap();
        symlink(".", scan.join("boucle")).unwrap();
        let (adresse, demandes) = faux_service(normal);
        let complet = scan_dir(&scan, &adresse);
        fs::remove_dir_all(&dir).unwrap();
        let mut demandes = demandes.lock().unwrap().clone();
        demandes.sort();
        assert_eq!(demandes, [MD5_AUTRE, MD5_BONJOUR].map(|h| format!("{h}\r\n")));
        assert!(complet);
    }

    #[test]
    fn ce_qui_n_est_pas_verifie_est_signale() {
        let dir = dossier("illisible");
        let (adresse, demandes) = faux_service(normal);
        symlink("absent", dir.join("casse")).unwrap();
        fs::write(dir.join("a.txt"), "bonjour").unwrap();
        let lien_casse = scan_dir(&dir, &adresse);
        fs::remove_file(dir.join("casse")).unwrap();
        // Lu comme un fichier, /dev/null serait vide : il y aurait une demande de trop.
        symlink("/dev/null", dir.join("peripherique")).unwrap();
        let peripherique = scan_dir(&dir, &adresse);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(*demandes.lock().unwrap(), [format!("{MD5_BONJOUR}\r\n"), format!("{MD5_BONJOUR}\r\n")]);
        assert_eq!([lien_casse, peripherique, scan_dir(&dir, &adresse)], [false; 3], "lien cassé, périphérique, dossier absent");
    }
}
