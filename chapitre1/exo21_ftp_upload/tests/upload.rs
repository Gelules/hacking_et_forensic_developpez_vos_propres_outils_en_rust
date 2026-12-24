use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Commandes et fichier reçus par le serveur.
type Received = (Vec<String>, Vec<u8>);

/// Serveur d'une seule session, en ASCII par défaut (RFC 959) : sans TYPE I, il ramène CRLF à LF.
/// Il écoute en IPv4 si la machine n'a pas l'adresse `ip`.
fn serve(ip: &'static str) -> (String, JoinHandle<Received>) {
    let listener = TcpListener::bind((ip, 0)).or_else(|_| TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let passive = TcpListener::bind((address.ip(), 0)).unwrap();
        let port = passive.local_addr().unwrap().port();
        let mut client = BufReader::new(listener.accept().unwrap().0);
        let (mut commands, mut stored) = (Vec::new(), Vec::new());
        let mut reply = "220 pret".to_string();
        loop {
            client.get_mut().write_all(format!("{reply}\r\n").as_bytes()).unwrap();
            let mut command = String::new();
            if client.read_line(&mut command).unwrap_or(0) == 0 {
                return (commands, stored);
            }
            let command = command.trim_end().to_string();
            reply = match command.split(' ').next().unwrap() {
                "USER" => "331 mot de passe".to_string(),
                "PASS" => "230 connecte".to_string(),
                "CWD" if command.ends_with("absent") => "550 dossier absent".to_string(),
                "CWD" => "250 ok".to_string(),
                "EPSV" => format!("229 mode passif (|||{port}|)"),
                // En IPv4 seulement. Comme derrière un NAT, rien n'écoute à l'adresse annoncée.
                "PASV" if address.is_ipv4() => format!("227 mode passif (127,0,0,2,{},{})", port >> 8, port & 255),
                "STOR" if command.ends_with("stdin") => "552 quota depasse".to_string(),
                "STOR" if commands.iter().any(|c| c == "CWD plein" || c == "CWD coupe") => {
                    // Le refus arrive pendant l'envoi : la connexion se ferme sur des octets non lus.
                    client.get_mut().write_all(b"150 pret a recevoir\r\n").unwrap();
                    passive.accept().unwrap().0.read_exact(&mut [0]).unwrap();
                    let full = commands.contains(&"CWD plein".to_string());
                    if full { "552 quota depasse" } else { "226 fini" }.to_string()
                }
                "STOR" => {
                    client.get_mut().write_all(b"150 pret a recevoir\r\n").unwrap();
                    passive.accept().unwrap().0.read_to_end(&mut stored).unwrap();
                    if !commands.contains(&"TYPE I".to_string()) {
                        let lines: Vec<&[u8]> = stored.split(|&b| b == b'\n').collect();
                        let lines = lines.iter().map(|l| l.strip_suffix(b"\r").unwrap_or(l));
                        stored = lines.collect::<Vec<_>>().join(&b'\n');
                    }
                    "226 fini".to_string()
                }
                "QUIT" => "221 au revoir".to_string(),
                _ => "200 ok".to_string(),
            };
            commands.push(command);
        }
    });
    (address.to_string(), server)
}

/// Lance l'outil, dont l'entrée standard donne un octet puis reste ouverte ; None s'il n'a pas fini en 5 s.
fn upload(args: &[&str]) -> Option<Output> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_exo21_ftp_upload"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Échoue si l'outil a déjà fini.
    let _ = child.stdin.as_ref().unwrap().write_all(b"x");
    for _ in 0..500 {
        if child.try_wait().unwrap().is_some() {
            return Some(child.wait_with_output().unwrap());
        }
        thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    None
}

/// Fichier local dans un sous-dossier, dont le contenu couvre tous les octets, CRLF compris.
fn local_file(name: &str) -> (PathBuf, Vec<u8>) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir_all(&dir).unwrap();
    let content = (0..=255).chain(*b"\r\n\n\r\r\n").collect::<Vec<u8>>().repeat(20);
    fs::write(dir.join("image.bin"), &content).unwrap();
    (dir, content)
}

#[test]
fn stores_an_identical_file_in_the_remote_folder() {
    let (address, server) = serve("127.0.0.1");
    let (dir, content) = local_file("exo21-ipv4");
    let output = upload(&[&address, "ftp", "secret", dir.join("image.bin").to_str().unwrap(), "depot"]);
    fs::remove_dir_all(dir).unwrap();
    let output = output.unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let (commands, stored) = server.join().unwrap();
    assert!(stored == content, "{} octets envoyés, {} stockés", content.len(), stored.len());
    assert_eq!(
        commands,
        ["USER ftp", "PASS secret", "CWD depot", "TYPE I", "PASV", "STOR image.bin", "QUIT"]
    );
}

#[test]
fn uploads_over_ipv6_without_a_remote_folder() {
    let (address, server) = serve("::1");
    let (dir, content) = local_file("exo21-ipv6");
    let output = upload(&[&address, "ftp", "secret", dir.join("image.bin").to_str().unwrap()]);
    fs::remove_dir_all(dir).unwrap();
    let output = output.unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let (commands, stored) = server.join().unwrap();
    assert!(stored == content, "{} octets envoyés, {} stockés", content.len(), stored.len());
    assert!(!commands.iter().any(|c| c.starts_with("CWD")), "{commands:?}");
}

#[test]
fn missing_remote_folder_is_an_error_and_nothing_is_stored() {
    let (address, server) = serve("127.0.0.1");
    let (dir, _) = local_file("exo21-absent");
    let output = upload(&[&address, "ftp", "secret", dir.join("image.bin").to_str().unwrap(), "absent"]);
    fs::remove_dir_all(dir).unwrap();
    let output = output.unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("550 dossier absent"));
    let (commands, _) = server.join().unwrap();
    assert!(!commands.iter().any(|c| c.starts_with("STOR")), "{commands:?}");
}

/// L'envoi vers « plein » est refusé : code 1 et réponse du serveur.
fn refused(path: &str) {
    let output = upload(&[&serve("127.0.0.1").0, "ftp", "secret", path, "plein"]).expect("l'outil ne rend pas la main");
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert!(error.contains("552 quota depasse"), "{error}");
}

#[test]
fn refused_upload_is_an_error() {
    let (dir, _) = local_file("exo21-refus");
    let path = dir.join("image.bin");
    // 64 Mo : l'envoi ne tient pas dans les tampons, il est coupé en route.
    fs::File::create(&path).unwrap().set_len(64 << 20).unwrap();
    refused(path.to_str().unwrap());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn upload_cut_by_the_server_is_an_error_even_if_confirmed() {
    let (dir, _) = local_file("exo21-coupe");
    let path = dir.join("image.bin");
    fs::File::create(&path).unwrap().set_len(64 << 20).unwrap();
    let output = upload(&[&serve("127.0.0.1").0, "ftp", "secret", path.to_str().unwrap(), "coupe"]);
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(output.unwrap().status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn upload_starts_before_the_end_of_the_file() {
    refused("/dev/stdin");
}

#[test]
fn local_folder_is_refused_before_creating_a_remote_file() {
    let (address, server) = serve("127.0.0.1");
    let output = upload(&[&address, "ftp", "secret", env!("CARGO_TARGET_TMPDIR")]).unwrap();
    assert_eq!(output.status.code(), Some(1));
    let (commands, _) = server.join().unwrap();
    assert!(!commands.iter().any(|c| c.starts_with("STOR")), "{commands:?}");
}

#[cfg(unix)]
#[test]
fn argument_not_in_utf8_is_an_error() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let output = Command::new(env!("CARGO_BIN_EXE_exo21_ftp_upload"))
        .args(["127.0.0.1", "ftp", "secret"])
        .arg(OsStr::from_bytes(b"\xe9t\xe9.bin"))
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.code() == Some(1) && error.contains("en UTF-8"), "{error}");
}
