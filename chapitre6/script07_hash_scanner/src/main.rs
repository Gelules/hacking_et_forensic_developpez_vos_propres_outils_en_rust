use md5::{Digest, Md5};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::{env, fs};
use walkdir::WalkDir;

/// Demande au service s'il connaît l'empreinte du fichier ; toute autre réponse qu'un verdict est une erreur.
fn verifie(path: &Path, service: &str, sortie: &mut impl Write) -> io::Result<()> {
    // Lire un tube nommé ou un périphérique pourrait ne jamais finir.
    if !fs::metadata(path)?.is_file() { return Err(io::Error::other("pas un fichier ordinaire")); }
    let hash = format!("{:x}", Md5::digest(fs::read(path)?));
    let mut affiche = |debut: &[u8]| sortie.write_all(&[debut, path.as_os_str().as_encoded_bytes(), b"\n"].concat()).unwrap();
    affiche(b"demande pour ");
    let mut stream = TcpStream::connect(service)?;
    stream.write_all(format!("{hash}\r\n").as_bytes())?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    // Un verdict répète l'empreinte, puis donne un horodatage et un taux de détection, ou NO_DATA, daté ou non.
    let verdict = response.lines().find(|l| l.starts_with(&hash)).unwrap_or_default();
    match verdict.split_whitespace().collect::<Vec<_>>()[..] {
        [_, "NO_DATA"] => {}
        [_, date, "NO_DATA"] if date.parse::<u64>().is_ok() => {}
        [_, date, taux] if date.parse::<u64>().is_ok() && taux.parse::<u8>().is_ok() => affiche(b"<INFECTED>:"),
        _ => return Err(io::Error::other(format!("réponse inexploitable {response:?}"))),
    }
    Ok(())
}

/// Rend faux si un fichier ou un dossier n'a pas pu être vérifié.
fn scan_dir(dir: &Path, service: &str, sortie: &mut impl Write) -> bool {
    let mut complet = true;
    for entry in WalkDir::new(dir) {
        let resultat = match entry {
            // Un lien vers un dossier n'est pas suivi, comme avec os.walk.
            Ok(entry) if entry.path().is_dir() => continue,
            Ok(entry) => verifie(entry.path(), service, sortie).map_err(|e| format!("{}: {e}", entry.path().display())),
            Err(e) => Err(e.to_string()),
        };
        if let Err(e) = resultat { eprintln!("non vérifié: {e}"); complet = false; }
    }
    complet
}

fn main() {
    let dir = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: script07_hash_scanner <dossier>");
        eprintln!("L'empreinte MD5 de chaque fichier est envoyée, en clair, à hash.cymru.com, un service tiers.");
        std::process::exit(1);
    });
    if !scan_dir(Path::new(&dir), "hash.cymru.com:43", &mut io::stdout()) { std::process::exit(1); }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    use std::net::TcpListener;
    use std::os::unix::{ffi::OsStrExt, fs::symlink};
    use std::thread;

    const MD5_MALWARE: &str = "f3f0c6e992b7562598d9865b6fe8b3a6";

    fn verdict(hash: &str) -> String {
        format!("{hash} 1258054790 {}\n", if hash == MD5_MALWARE { "83" } else { "NO_DATA" })
    }

    /// Scanne un dossier rempli par `prepare`, contre un faux service ; rend les lignes affichées, triées, et « complet ».
    fn scanne(nom: &str, repond: fn(&str) -> String, prepare: impl Fn(&Path)) -> (Vec<String>, bool) {
        let dir = env::temp_dir().join(format!("script07_{nom}_{}", std::process::id()));
        fs::create_dir_all(dir.join("sous")).unwrap();
        prepare(&dir);
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let service = ecoute.local_addr().unwrap().to_string();
        thread::spawn(move || for client in ecoute.incoming() {
            let mut client = client.unwrap();
            let mut demande = [0; 34];
            client.read_exact(&mut demande).unwrap();
            let hash = str::from_utf8(&demande).unwrap().strip_suffix("\r\n").unwrap();
            client.write_all(repond(hash).as_bytes()).unwrap();
        });
        let mut sortie = Vec::new();
        let complet = scan_dir(&dir, &service, &mut sortie);
        fs::remove_dir_all(&dir).unwrap();
        let sortie = sortie.escape_ascii().to_string().replace(&format!("{}/", dir.as_os_str().as_bytes().escape_ascii()), "");
        let mut lignes: Vec<String> = sortie.split_terminator("\\n").map(String::from).collect();
        lignes.sort();
        (lignes, complet)
    }

    #[test]
    fn seul_le_fichier_reconnu_est_infecte() {
        let (lignes, complet) = scanne("verdict", verdict, |dir| {
            fs::write(dir.join(OsStr::from_bytes(b"sous/malware_\xe9")), "malware").unwrap();
            fs::write(dir.join("sain.txt"), "bonjour").unwrap();
            // Suivi, ce lien ferait demander malware une seconde fois.
            symlink("sous", dir.join("raccourci")).unwrap();
        });
        assert_eq!(lignes, [r"<INFECTED>:sous/malware_\xe9", "demande pour sain.txt", r"demande pour sous/malware_\xe9"]);
        assert!(complet);
    }

    #[test]
    fn pas_de_verdict_sans_reponse_exploitable() {
        for (cas, repond) in [
            ("vide", (|_| String::new()) as fn(&str) -> String),
            ("message d'erreur", |_| "Error: too many queries, try again later\n".into()),
            ("erreur citant l'empreinte", |hash| format!("Error: {hash} 42\n")),
            ("erreur commençant par l'empreinte", |hash| format!("{hash}: error 42\n")),
            ("erreur finissant par NO_DATA", |hash| format!("{hash}: error NO_DATA\n")),
            ("coupée après l'horodatage", |hash| format!("{hash} 1258054790 ")),
            ("coupée dans NO_DATA", |hash| format!("{hash} 1258054790 NO_DA")),
        ] {
            let resultat = scanne("reponse", repond, |dir| fs::write(dir.join("a.txt"), "a").unwrap());
            assert_eq!(resultat, (vec!["demande pour a.txt".into()], false), "{cas}");
        }
    }

    #[test]
    fn no_data_sans_horodatage_est_un_verdict() {
        let resultat = scanne("court", |hash| format!("{hash} NO_DATA\n"), |dir| fs::write(dir.join("a.txt"), "a").unwrap());
        assert_eq!(resultat, (vec!["demande pour a.txt".into()], true));
    }

    #[test]
    fn ce_qui_n_est_pas_verifie_est_signale_et_le_reste_est_demande() {
        // Lu comme un fichier, /dev/null serait vide : il y aurait une demande de plus.
        for cible in ["absent", "/dev/null"] {
            // Quel que soit l'ordre de lecture, un des deux dossiers est lu après un premier lien.
            let resultat = scanne("illisible", verdict, |dir| for sous in ["sous", "sous2"] {
                fs::create_dir_all(dir.join(sous)).unwrap();
                symlink(cible, dir.join(sous).join("lien")).unwrap();
                fs::write(dir.join(sous).join("a.txt"), "a").unwrap();
            });
            assert_eq!(resultat, (vec!["demande pour sous/a.txt".into(), "demande pour sous2/a.txt".into()], false), "{cible}");
        }
    }
}
