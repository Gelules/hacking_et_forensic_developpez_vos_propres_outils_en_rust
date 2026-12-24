use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::Duration;

/// Contenu du serveur, un caractère par octet. Une clé finie par « / » est un dossier : sa valeur répond à LIST.
type Tree = &'static [(&'static str, &'static str)];

const SERVER: Tree = &[
    ("/", "drwxr-xr-x 2 ftp ftp 0 Mar 20 2003 pub\r\n"),
    (
        "/pub/",
        "total 12\r\n\
         drwxr-xr-x 2 ftp ftp 0 Mar 20 2003 .\r\n\
         drwxr-xr-x 2 ftp ftp 0 Mar 20 2003 ..\r\n\
         drwxr-xr-x. 2 ftp ftp 0 Mar 20 2003 v1 beta\r\n\
         lrwxrwxrwx 1 ftp ftp 7 Mar 20 2003 lien -> v1 beta\r\n\
         -rw-r--r--+ 1 ftp ftp 5 Mar 20 10:18  deux  espaces\r\n\
         -rw-r--r-- 1 ftp ftp 5 Mar 20 10:18 \u{e9}t\u{e9}.txt\r\n",
    ),
    ("/pub/ deux  espaces", "deux\n"),
    ("/pub/\u{e9}t\u{e9}.txt", "chaud"),
    // Une colonne de moins : pas de groupe.
    ("/pub/v1 beta/", "-rw-r--r-- 1 ftp 7 Mar 20 2003 a.bin\r\n"),
    ("/pub/v1 beta/a.bin", "\u{1f}\u{8b}\n\r\n\0\u{ff}"),
    ("/pub/lien/", "-rw-r--r-- 1 ftp 7 Mar 20 2003 a.bin\r\n"),
    ("/pub/lien/a.bin", "\u{1f}\u{8b}\n\r\n\0\u{ff}"),
];

fn bytes(text: &str) -> Vec<u8> {
    text.chars().map(|c| c as u8).collect()
}

/// Serveur d'une seule session, en ASCII par défaut (RFC 959). RETR coupe à mi-chemin un fichier « coupe… ».
/// Il écoute en IPv4 si la machine n'a pas l'adresse `ip`.
fn serve(ip: &'static str, tree: Tree) -> String {
    let listener = TcpListener::bind((ip, 0)).or_else(|_| TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        let find = |path: &str| tree.iter().find(|(key, _)| *key == path).map(|(_, value)| *value);
        let mut client = BufReader::new(listener.accept().unwrap().0);
        let mut passive = TcpListener::bind((address.ip(), 0)).unwrap();
        let (mut cwd, mut binary) = ("/".to_string(), false);
        let mut reply = "220 pret".to_string();
        loop {
            client.get_mut().write_all(&bytes(&format!("{reply}\r\n"))).unwrap();
            let mut line = Vec::new();
            if client.read_until(b'\n', &mut line).unwrap_or(0) == 0 {
                return;
            }
            let line: String = line.iter().map(|&b| char::from(b)).collect();
            let line = line.trim_end_matches("\r\n");
            let (command, argument) = line.split_once(' ').unwrap_or((line, ""));
            let path = match argument {
                "" | "." => cwd.clone(),
                _ if argument.starts_with('/') => argument.to_string(),
                _ => format!("{cwd}{argument}"),
            };
            let folder = format!("{}/", path.trim_end_matches('/'));
            if command == "PASV" || command == "EPSV" {
                passive = TcpListener::bind((address.ip(), 0)).unwrap();
            }
            let port = passive.local_addr().unwrap().port();
            reply = match command {
                "USER" => "331 mot de passe".to_string(),
                "PASS" => "230 connecte".to_string(),
                "QUIT" => "221 au revoir".to_string(),
                "TYPE" => {
                    binary = argument == "I";
                    "200 ok".to_string()
                }
                "PWD" if cwd == "/" => "257 \"/\"".to_string(),
                // Un guillemet du chemin est doublé (RFC 959).
                "PWD" => format!("257 \"{}\"", cwd.trim_end_matches('/').replace('"', "\"\"")),
                "CWD" if find(&folder).is_some() => {
                    cwd = folder;
                    "250 ok".to_string()
                }
                "EPSV" => format!("229 mode passif (|||{port}|)"),
                // En IPv4 seulement. Comme derrière un NAT, rien n'écoute à l'adresse annoncée.
                "PASV" if address.is_ipv4() => format!("227 mode passif (127,0,0,2,{},{})", port >> 8, port & 255),
                "LIST" => {
                    client.get_mut().write_all(b"150 liste\r\n").unwrap();
                    passive.accept().unwrap().0.write_all(&bytes(find(&cwd).unwrap())).unwrap();
                    "226 fini".to_string()
                }
                "RETR" if find(&path).is_some() => {
                    client.get_mut().write_all(b"150 envoi\r\n").unwrap();
                    let mut content = bytes(find(&path).unwrap());
                    if !binary {
                        content = bytes(&find(&path).unwrap().replace('\n', "\r\n"));
                    }
                    let cut = path.contains("/coupe");
                    if cut {
                        content.truncate(content.len() / 2);
                    }
                    passive.accept().unwrap().0.write_all(&content).unwrap();
                    if cut { "426 transfert interrompu" } else { "226 fini" }.to_string()
                }
                _ => "550 refuse".to_string(),
            };
        }
    });
    address.to_string()
}

/// Dossier de travail vide, où l'outil crée ftp_download.
fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("exo24-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("ftp_download")).unwrap();
    dir
}

/// Lance l'outil dans `dir`, puis supprime `dir`. Rend aussi les fichiers trouvés, « chemin : contenu ».
fn mirror(dir: &Path, server: &str, folder: impl AsRef<OsStr>) -> (Output, Vec<String>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_exo24_ftp_recursive_download"))
        .arg(server)
        .arg(folder)
        .current_dir(dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut finished = false;
    for _ in 0..500 {
        finished = child.try_wait().unwrap().is_some();
        if finished {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    if !finished {
        child.kill().unwrap();
    }
    let output = child.wait_with_output().unwrap();
    let (mut files, mut folders) = (Vec::new(), vec![dir.to_path_buf()]);
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(dir).unwrap().as_os_str().as_encoded_bytes();
                files.push(format!("{} : {}", name.escape_ascii(), fs::read(&path).unwrap().escape_ascii()));
            }
        }
    }
    files.sort();
    fs::remove_dir_all(dir).unwrap();
    assert!(finished, "l'outil n'a pas rendu la main en 5 s");
    (output, files)
}

#[test]
fn copies_the_tree_byte_for_byte_without_following_links() {
    for (ip, folder) in [("127.0.0.1", "/pub"), ("::1", "/pub/"), ("127.0.0.1", "pub")] {
        let (output, files) = mirror(&workdir("arbre"), &serve(ip, SERVER), folder);
        assert!(output.status.success(), "{ip} {folder} : {}", String::from_utf8_lossy(&output.stderr));
        let expected = [
            r"ftp_download/ deux  espaces : deux\n",
            r"ftp_download/\xe9t\xe9.txt : chaud",
            r"ftp_download/v1 beta/a.bin : \x1f\x8b\n\r\n\x00\xff",
        ];
        assert_eq!(files, expected, "{ip} {folder}");
    }
}

#[test]
fn dot_copies_the_current_folder() {
    let (output, files) = mirror(&workdir("point"), &serve("127.0.0.1", SERVER), ".");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(files.len(), 3, "{files:?}");
}

#[test]
fn quotes_in_the_folder_name_are_kept() {
    const TREE: Tree = &[("/a \"b\"/", "-rw-r--r-- 1 ftp ftp 5 Mar 20 2003 a\r\n"), ("/a \"b\"/a", "un")];
    let (output, files) = mirror(&workdir("guillemets"), &serve("127.0.0.1", TREE), "/a \"b\"");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(files, ["ftp_download/a : un"]);
}

#[cfg(unix)]
#[test]
fn folder_argument_in_latin1_is_copied() {
    const TREE: Tree = &[("/\u{e9}t\u{e9}/", "-rw-r--r-- 1 ftp ftp 5 Mar 20 2003 a\r\n"), ("/\u{e9}t\u{e9}/a", "un")];
    let folder: &OsStr = std::os::unix::ffi::OsStrExt::from_bytes(b"/\xe9t\xe9");
    let (output, files) = mirror(&workdir("latin1"), &serve("127.0.0.1", TREE), folder);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(files, ["ftp_download/a : un"]);
}

#[test]
fn every_listing_format_is_copied() {
    // Sans groupe, date ISO, groupe avec un espace, jour avant le mois, puis DOS : un nom coupé donnerait « c.txt ».
    // Puis ls en italien (« 10.18 »), allemand (deux espaces après l'année, ici égale à la taille)
    // et tchèque (espace insécable avant le mois).
    const TREE: Tree = &[
        (
            "/pub/",
            "-rw-r--r-- 1 ftp ftp 5 Mar 20 2003 c.txt\r\n\
             -rw-r--r-- 1 ftp 2003 Mar 20 2003 1 c.txt\r\n\
             -rw-r--r-- 1 ftp ftp 5 2003-03-20 10:18 2 c.txt\r\n\
             -rw-r--r-- 1 ftp domain users 2003 Mar 20 2003 3 c.txt\r\n\
             -rw-r--r-- 1 ftp ftp 5 20 mars  2003 4 c.txt\r\n\
             03-20-03  10:18AM                    5 5 c.txt\r\n\
             20-03-2003  22:18       <DIR>          6 c.txt\r\n\
             -rw-r--r-- 1 ftp ftp 5 20 mar 10.18 7 2024 c.txt\r\n\
             -rw-r--r-- 1 ftp ftp  2003 20. M\u{e4}r 2003  8 c.txt\r\n\
             -rw-r--r-- 1 ftp ftp 1234 20.\u{c2}\u{a0}b\u{c5}\u{99}e 10.18 9 c.txt\r\n",
        ),
        ("/pub/6 c.txt/", "insgesamt 8\r\n-rw-r--r-- 1 ftp ftp 5 Mar 20 2003 six\r\n"),
        ("/pub/6 c.txt/six", ""),
        ("/pub/c.txt", "zero"),
        ("/pub/1 c.txt", "un"),
        ("/pub/2 c.txt", "deux"),
        ("/pub/3 c.txt", "trois"),
        ("/pub/4 c.txt", "quatre"),
        ("/pub/5 c.txt", "cinq"),
        ("/pub/7 2024 c.txt", "sept"),
        ("/pub/8 c.txt", "huit"),
        ("/pub/9 c.txt", "neuf"),
    ];
    let (output, files) = mirror(&workdir("formats"), &serve("127.0.0.1", TREE), "/pub");
    assert_eq!((output.status.code(), String::from_utf8_lossy(&output.stderr)), (Some(0), "".into()));
    let expected = [
        "1 c.txt : un",
        "2 c.txt : deux",
        "3 c.txt : trois",
        "4 c.txt : quatre",
        "5 c.txt : cinq",
        "6 c.txt/six : ",
        "7 2024 c.txt : sept",
        "8 c.txt : huit",
        "9 c.txt : neuf",
        "c.txt : zero",
    ];
    assert_eq!(files, expected.map(|file| format!("ftp_download/{file}")));
}

/// Lance l'outil sur /pub, attend un échec et rend son message et les fichiers présents.
fn failure(dir: &Path, tree: Tree) -> (String, Vec<String>) {
    let (output, files) = mirror(dir, &serve("127.0.0.1", tree), "/pub");
    assert_eq!(output.status.code(), Some(1));
    (String::from_utf8(output.stderr).unwrap(), files)
}

#[test]
fn refused_file_is_an_error() {
    const TREE: Tree = &[("/pub/", "-rw-r--r-- 1 ftp ftp 5 Mar 20 2003 interdit.txt\r\n")];
    let (error, files) = failure(&workdir("refus"), TREE);
    assert!(error.contains("/pub/interdit.txt") && error.contains("550 refuse"), "{error}");
    assert!(files.is_empty(), "{files:?}");
}

#[test]
fn interrupted_transfer_keeps_the_previous_copy() {
    const TREE: Tree = &[
        ("/pub/", "-rw-r--r-- 1 ftp ftp 10 Mar 20 2003 coupe.bin\r\n"),
        ("/pub/coupe.bin", "0123456789"),
    ];
    let dir = workdir("coupure");
    fs::write(dir.join("ftp_download/coupe.bin"), "copie d'hier").unwrap();
    let (error, files) = failure(&dir, TREE);
    assert!(error.contains("/pub/coupe.bin") && error.contains("426"), "{error}");
    assert_eq!(files, [r"ftp_download/coupe.bin : copie d\'hier"]);
}

#[test]
fn partial_file_never_overwrites_another_file() {
    const TREE: Tree = &[
        (
            "/pub/",
            "-rw-r--r-- 1 ftp ftp 5 Mar 20 2003 a\r\n\
             -rw-r--r-- 1 ftp ftp 5 Mar 20 2003 ftp_download.part\r\n\
             -rw-r--r-- 1 ftp ftp 5 Mar 20 2003 z\r\n",
        ),
        ("/pub/a", "un"),
        ("/pub/ftp_download.part", "deux"),
        ("/pub/z", "trois"),
    ];
    let dir = workdir("provisoire");
    fs::write(dir.join("ftp_download.part"), "autre fichier").unwrap();
    let (error, files) = failure(&dir, TREE);
    assert!(error.contains("nom refusé: ftp_download.part"), "{error}");
    assert_eq!(files, ["ftp_download.part : autre fichier", "ftp_download/a : un"]);
}

#[test]
fn local_folder_in_the_way_is_an_error_and_leaves_no_partial_file() {
    const TREE: Tree = &[("/pub/", "-rw-r--r-- 1 ftp ftp 5 Mar 20 2003 a\r\n"), ("/pub/a", "un")];
    let dir = workdir("dossier");
    fs::create_dir(dir.join("ftp_download/a")).unwrap();
    let (error, files) = failure(&dir, TREE);
    assert!(error.contains("/pub/a: "), "{error}");
    assert!(files.is_empty(), "{files:?}");
}

#[test]
fn missing_folder_is_an_error() {
    let (error, _) = failure(&workdir("absent"), &[("/", "")]);
    assert!(error.contains("550 refuse"), "{error}");
}

#[test]
fn refused_subfolder_is_an_error() {
    const TREE: Tree = &[("/pub/", "drwx------ 2 ftp ftp 0 Mar 20 2003 prive\r\n")];
    let (error, _) = failure(&workdir("prive"), TREE);
    assert!(error.contains("/pub/prive") && error.contains("550 refuse"), "{error}");
}

#[test]
fn name_cut_to_that_of_another_file_is_an_error() {
    // En polonais, ls date un vieux fichier « 2003-03-20 » : c'est « 2024 » qui passe pour l'année.
    // Dans l'ordre de ls, le nom mal coupé vient en premier.
    const TREE: Tree = &[
        (
            "/pub/",
            "-rw-r--r-- 1 ftp ftp 5 2003-03-20  bilan 2024 c.txt\r\n\
             -rw-r--r-- 1 ftp ftp 5 03-20 10:18 c.txt\r\n",
        ),
        ("/pub/c.txt", "zero"),
        ("/pub/bilan 2024 c.txt", "bilan"),
    ];
    let (error, files) = failure(&workdir("coupe"), TREE);
    assert!(error.contains("bilan 2024 c.txt"), "{error}");
    assert_eq!(files, ["ftp_download/c.txt : zero"]);
}

#[test]
fn dotted_word_of_a_name_is_not_a_time() {
    // « 2003-03-20 » n'est pas reconnu : pris pour l'heure, « 20.03 » arrêterait la copie sur « c.txt », absent.
    const TREE: Tree = &[
        (
            "/pub/",
            "-rw-r--r-- 1 ftp ftp 5 2003-03-20  facture 20.03 c.txt\r\n\
             -rw-r--r-- 1 ftp ftp 5 2003-03-20  congés 12.03 - 15.03 c.txt\r\n\
             -rw-r--r-- 1 ftp ftp 5 2003-03-20  salle 21\u{c2}\u{b0} 12.03 d.txt\r\n\
             -rw-r--r-- 1 ftp ftp 5 03-20 10:18 fin.txt\r\n",
        ),
        ("/pub/fin.txt", "copie"),
    ];
    let (error, files) = failure(&workdir("point-dans-le-nom"), TREE);
    assert!(error.contains("facture 20.03 c.txt") && error.contains("12.03 - 15.03 c.txt"), "{error}");
    assert!(error.contains("salle 21° 12.03 d.txt"), "{error}");
    assert_eq!(files, ["ftp_download/fin.txt : copie"]);
}

#[test]
fn copy_continues_after_an_unknown_line_but_fails() {
    const TREE: Tree = &[
        (
            "/pub/",
            "drwxr-xr-x 2 ftp ftp 0 Mar 20 2003 sous\r\n\
             -rw-r--r-- 1 ftp ftp 5 Mar 20 2003 fin.txt\r\n",
        ),
        ("/pub/sous/", "ls: cannot open directory '/pub/a b': Permission denied\r\n"),
        ("/pub/fin.txt", "copie"),
    ];
    let (error, files) = failure(&workdir("inconnue"), TREE);
    assert!(error.contains("ls: cannot open directory '/pub/a b': Permission denied"), "{error}");
    assert_eq!(files, ["ftp_download/fin.txt : copie"]);
}

#[test]
fn name_that_leaves_the_folder_is_refused() {
    const TREE: Tree = &[
        ("/pub/", "-rw-r--r-- 1 ftp ftp 5 Mar 20 2003 ../evasion\r\n"),
        ("/pub/../evasion", "piege"),
    ];
    let (error, files) = failure(&workdir("evasion"), TREE);
    assert!(error.contains("../evasion"), "{error}");
    assert!(files.is_empty(), "{files:?}");
}

#[test]
fn folder_is_mandatory() {
    let output = Command::new(env!("CARGO_BIN_EXE_exo24_ftp_recursive_download")).arg("127.0.0.1:1").output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.starts_with(b"Usage"), "{}", String::from_utf8_lossy(&output.stderr));
}
