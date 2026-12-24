use std::collections::HashMap;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::time::Duration;
use suppaftp::types::FileType;
use suppaftp::{Encoding, FtpError, FtpStream, Mode};

const PART: &str = "ftp_download.part";

/// Un caractère par octet : les noms reviennent au serveur tels qu'il les a donnés, UTF-8 ou non.
#[derive(Debug)]
struct Latin1;

impl Encoding for Latin1 {
    fn decode(&self, bytes: &[u8]) -> String {
        bytes.iter().map(|&b| char::from(b)).collect()
    }

    fn encode(&self, text: &str) -> io::Result<Vec<u8>> {
        text.chars().map(|c| u8::try_from(c).map_err(io::Error::other)).collect()
    }
}

/// Texte lisible d'un nom décodé par Latin1.
fn shown(name: &str) -> String {
    String::from_utf8_lossy(&Latin1.encode(name).unwrap_or(name.into())).into_owned()
}

/// Nom local formé des mêmes octets que le nom distant ; hors d'Unix, il doit être en UTF-8.
fn local_name(name: &str) -> Result<OsString, Box<dyn Error>> {
    let bytes = Latin1.encode(name)?;
    #[cfg(unix)]
    let local: OsString = std::os::unix::ffi::OsStringExt::from_vec(bytes);
    #[cfg(not(unix))]
    let local: OsString = String::from_utf8(bytes)?.into();
    // Un nom comme « ../x » ferait écrire hors du dossier de copie ; PART serait écrasé par le fichier suivant.
    if name == PART || Path::new(&local).file_name() != Some(&local) {
        return Err(format!("nom refusé: {}", shown(name)).into());
    }
    Ok(local)
}

/// Type et nom d'une ligne de LIST, au format DOS (celui d'IIS) ou Unix.
fn parse(line: &str) -> Option<(char, &str)> {
    let mut rest = line;
    // Chaque colonne avec ce qui la suit : un seul espace précède le nom, les autres en font partie.
    let mut columns = std::iter::from_fn(|| {
        let (word, after) = rest.split_once(' ')?;
        rest = after.trim_start_matches(' ');
        Some((word, after))
    });
    if line.starts_with(|c: char| c.is_ascii_digit()) {
        // DOS : date, heure, puis « <DIR> » ou la taille.
        columns.nth(1).filter(|(time, _)| time.contains(':'))?;
        return match columns.next()? {
            ("<DIR>", name) => Some(('d', name.trim_start_matches(' '))),
            (size, name) => size.starts_with(|c: char| c.is_ascii_digit()).then_some(('-', name)),
        };
    }
    // Un message d'erreur de ls n'a pas les neuf droits d'Unix.
    if !line.get(1..10)?.bytes().all(|b| b"-rwxsStTlL".contains(&b)) {
        return None;
    }
    // Le nom suit l'heure (sixième colonne au plus tôt) ou l'année (septième) : avant, « 2003 » est une taille.
    let mut before = ["", ""];
    let (_, (word, name)) = columns.enumerate().find(|(i, (word, _))| {
        // « 10.18 » n'est une heure que juste après le jour ou le mois : « facture 20.03 c.txt » est un nom.
        // En tchèque, une espace insécable colle le mois au jour : « 20. bře 10.18 ».
        let day = |w: &&str| {
            let (day, month) = w.split_once('.').unwrap_or((w, ""));
            matches!(day.parse(), Ok(1..=31)) && (month.is_empty() || month.starts_with(['\u{c2}', '\u{a0}']))
        };
        let dated = word.contains(':') || before.iter().any(day);
        before = [before[1], word];
        *i > 4 && dated && is_time(word) || *i > 5 && matches!(word.parse(), Ok(1600..=2199))
    })?;
    // En allemand, ls aligne l'année par une espace après elle, pas avant : « 20. Mär 2003  nom ».
    let aligned_after = !is_time(word) && !line[..line.len() - name.len()].ends_with(&format!("  {word} "));
    Some((line.chars().next()?, name.strip_prefix(' ').filter(|_| aligned_after).unwrap_or(name)))
}

/// « 10:18 », ou « 10.18 » : ls l'écrit ainsi en italien, suédois, tchèque et hongrois.
fn is_time(word: &str) -> bool {
    word.contains(':') || word.len() == 5 && word.get(2..3) == Some(".") && word.parse::<f32>().is_ok()
}

/// Écrit d'abord dans un fichier provisoire : un fichier tronqué ne porte jamais son vrai nom.
fn download_file(ftp: &mut FtpStream, remote: &str, local: &Path) -> Result<u64, Box<dyn Error>> {
    // Dans le même dossier : un renommage ne passe pas d'un système de fichiers à un autre.
    let part = &local.with_file_name(PART);
    let mut file = File::create(part)?;
    let size = ftp
        .retr(remote, |reader| io::copy(reader, &mut file).map_err(FtpError::ConnectionError))
        .inspect_err(|_| drop(fs::remove_file(part)))?;
    fs::rename(part, local).inspect_err(|_| drop(fs::remove_file(part)))?;
    Ok(size)
}

/// Rend faux si une ligne de liste n'a pas été reconnue : il peut manquer un fichier.
fn download_dir(ftp: &mut FtpStream, remote: &str, local: &Path) -> Result<bool, Box<dyn Error>> {
    println!("**** Répertoire en cours: {}", shown(remote));
    // CWD signale un dossier absent ; LIST peut y répondre par une liste vide.
    ftp.cwd(remote).map_err(|e| format!("{}: {e}", shown(remote)))?;
    fs::create_dir_all(local)?;
    let parent = remote.trim_end_matches('/');
    let mut complete = true;
    let mut seen = HashMap::new();
    for line in ftp.list(None)? {
        let entry = parse(&line);
        // Deux fois le même nom : l'un des deux est mal coupé, sans qu'on sache lequel. Les deux lignes sont signalées.
        let twin = entry.and_then(|(_, name)| seen.insert(name.to_string(), line.clone()));
        if let Some(twin) = &twin {
            eprintln!("Ligne de liste non reconnue: {}", shown(twin));
        }
        match entry.filter(|_| twin.is_none()) {
            Some((_, "." | "..")) => {}
            Some(('d', name)) => {
                complete &= download_dir(ftp, &format!("{parent}/{name}"), &local.join(local_name(name)?))?
            }
            Some(('-', name)) => {
                let path = format!("{parent}/{name}");
                let size = download_file(ftp, &path, &local.join(local_name(name)?))
                    .map_err(|e| format!("{}: {e}", shown(&path)))?;
                println!("Téléchargé: {} ({size} octets)", shown(&path));
            }
            Some(('l' | 'b' | 'c' | 'p' | 's', _)) => {
                eprintln!("Ignoré, ni fichier ni dossier: {}", shown(&line))
            }
            // « total 12 », dans la langue du serveur.
            _ if line.split_once(' ').is_some_and(|(_, n)| n.parse::<u64>().is_ok()) => {}
            _ => {
                eprintln!("Ligne de liste non reconnue: {}", shown(&line));
                complete = false;
            }
        }
    }
    Ok(complete)
}

/// « hôte » ou « hôte:port » ; une adresse IPv6 nue contient plusieurs « : ».
fn address(host: &str) -> String {
    let port = if host.matches(':').count() == 1 || host.contains("]:") { "" } else { ":21" };
    format!("{host}{port}")
}

fn run(server: &str, dir: &str) -> Result<(), Box<dyn Error>> {
    let mut ftp = FtpStream::connect(address(server))?;
    // Sans limite, un serveur qui ne confirme jamais le transfert bloquerait l'outil.
    ftp.get_ref().set_read_timeout(Some(Duration::from_secs(60)))?;
    if ftp.get_ref().peer_addr()?.is_ipv6() {
        ftp.set_mode(Mode::ExtendedPassive);
    }
    // Comme ftplib : de l'adresse annoncée par PASV, seul le port sert.
    ftp.set_passive_nat_workaround(true);
    ftp.set_encoding(Latin1);
    ftp.login("anonymous", "anonymous@")?;
    ftp.transfer_type(FileType::Binary)?;
    // PWD rend un chemin absolu, même si l'argument est relatif ; il y double les guillemets.
    ftp.cwd(dir)?;
    let dir = ftp.pwd()?.replace("\"\"", "\"");
    let complete = download_dir(&mut ftp, &dir, Path::new("ftp_download"))?;
    ftp.quit()?;
    if !complete {
        return Err("copie peut-être incomplète, à cause des lignes non reconnues".into());
    }
    Ok(())
}

fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <serveur[:port]> <dossier distant>", args[0].display());
        std::process::exit(1);
    }
    if let Err(e) = run(&args[1].to_string_lossy(), &Latin1.decode(args[2].as_encoded_bytes())) {
        eprintln!("Erreur: {e}");
        std::process::exit(1);
    }
}

#[test]
fn port_21_is_the_default() {
    let addresses = ["hote", "hote:2121", "::1", "[::1]:2121"].map(address);
    assert_eq!(addresses, ["hote:21", "hote:2121", "::1:21", "[::1]:2121"]);
}
