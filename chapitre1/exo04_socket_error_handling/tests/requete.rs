use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::thread::{self, JoinHandle};

fn tool(port: u16, file: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_exo04_socket_error_handling"));
    command.args(["127.0.0.1", &port.to_string()]).arg(file);
    command
}

// Répond à une seule requête, puis la rend.
fn serve() -> (u16, JoinHandle<Vec<u8>>) {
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
        // Sans retour à la ligne, la sortie standard retient ces octets jusqu'à flush().
        stream.write_all(b"caf\xe9").unwrap();
        request
    });
    (port, server)
}

#[test]
fn demande_le_fichier_au_serveur_sans_toucher_au_fichier_local() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exo04_requete");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("index.html"), "contenu local").unwrap();

    let (port, server) = serve();
    let output = tool(port, "index.html").current_dir(&dir).output().unwrap();
    let local = fs::read_to_string(dir.join("index.html")).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let request = server.join().unwrap().escape_ascii().to_string();
    assert_eq!(request, r"GET index.html HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n");
    assert_eq!(output.stdout, b"caf\xe9");
    assert_eq!(local, "contenu local");
}

#[cfg(unix)]
#[test]
fn envoie_tel_quel_un_nom_qui_n_est_pas_en_utf8() {
    use std::os::unix::ffi::OsStrExt;

    let (port, server) = serve();
    let output = tool(port, OsStr::from_bytes(b"/caf\xe9.html")).output().unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let request = server.join().unwrap().escape_ascii().to_string();
    assert_eq!(request, r"GET /caf\xe9.html HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n");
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
    let output = tool(port, "index.html").output().unwrap();

    assert_eq!(output.stdout, b"debut");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("incomplète"));
}

#[cfg(target_os = "linux")]
#[test]
fn n_accuse_pas_la_reception_quand_le_disque_est_plein() {
    let (port, _) = serve();
    let full = fs::File::create("/dev/full").unwrap();
    let output = tool(port, "/").stdout(full).output().unwrap();

    let message = String::from_utf8(output.stderr).unwrap();
    assert_eq!(message, "Réponse incomplète: No space left on device (os error 28)\n");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn signale_une_connexion_refusee() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let output = tool(port, "index.html").output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Connexion impossible"));
}
