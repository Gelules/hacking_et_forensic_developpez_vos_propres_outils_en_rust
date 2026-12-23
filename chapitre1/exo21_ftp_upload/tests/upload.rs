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
fn serve(ip: &'static str) -> (String, JoinHandle<Received>) {
    let listener = TcpListener::bind((ip, 0)).unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let server = thread::spawn(move || {
        let passive = TcpListener::bind((ip, 0)).unwrap();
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
                // Comme busybox et vsftpd : pas d'adresse IPv4 à donner à un client IPv6.
                "PASV" if ip == "::1" => format!("227 mode passif (0,0,0,0,{},{})", port >> 8, port & 255),
                "PASV" => format!("227 mode passif (127,0,0,1,{},{})", port >> 8, port & 255),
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
    (address, server)
}

/// Lance l'outil ; None s'il n'a pas fini en 5 s.
fn upload(args: &[&str]) -> Option<Output> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_exo21_ftp_upload"))
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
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

#[test]
fn banner_cut_in_the_middle_is_an_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    thread::spawn(move || listener.accept().unwrap().0.write_all(b"220-Bienvenue\r\n"));
    let output = upload(&[&address, "ftp", "secret", "image.bin"]);
    assert_eq!(output.expect("l'outil ne rend pas la main").status.code(), Some(1));
}
