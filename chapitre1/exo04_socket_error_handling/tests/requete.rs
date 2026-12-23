use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};
use std::thread;

fn run(dir: &Path, port: u16) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo04_socket_error_handling"))
        .args(["127.0.0.1", &port.to_string(), "index.html"])
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn demande_le_fichier_au_serveur_sans_toucher_au_fichier_local() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exo04_requete");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("index.html"), "contenu local").unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        stream.write_all(b"HTTP/1.0 200 OK\r\n\r\ncaf\xe9").unwrap();
        request
    });
    let output = run(&dir, port);
    let local = fs::read_to_string(dir.join("index.html")).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let request = server.join().unwrap();
    assert!(request.starts_with(b"GET index.html HTTP/1.0\r\n"), "{}", request.escape_ascii());
    assert_eq!(output.stdout, b"HTTP/1.0 200 OK\r\n\r\ncaf\xe9");
    assert_eq!(local, "contenu local");
}

#[test]
fn signale_une_reponse_interrompue_apres_avoir_affiche_le_debut() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        // La fin de la requête reste non lue : la fermeture envoie donc un RST au client.
        stream.read_exact(&mut [0]).unwrap();
        stream.write_all(b"debut").unwrap();
    });
    let output = run(Path::new(env!("CARGO_TARGET_TMPDIR")), port);

    assert_eq!(output.stdout, b"debut");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("incomplète"));
}

#[test]
fn signale_une_connexion_refusee() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let output = run(Path::new(env!("CARGO_TARGET_TMPDIR")), port);

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Connexion impossible"));
}
