use std::env;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};

const USAGE: &str = "\
Usage: exo10_remote_shell [adresse[:port]]
Attend une connexion, sur 127.0.0.1:1338 par défaut, et ouvre un shell à qui envoie « root ».
Ce mot n'est pas un vrai contrôle d'accès : contrairement au livre, qui écoute sur toutes
les interfaces, il faut donner 0.0.0.0 pour accepter les autres machines.";

// Comme os.execl dans le livre, le shell remplace l'outil : arrêter l'un arrête l'autre.
#[cfg(unix)]
fn open_shell(client: TcpStream) -> io::Result<()> {
    use std::os::{fd::OwnedFd, unix::process::CommandExt};

    let socket = OwnedFd::from(client);
    let error = std::process::Command::new("/bin/sh")
        .stdin(socket.try_clone()?)
        .stdout(socket.try_clone()?)
        .stderr(socket)
        .exec();
    Err(error)
}

#[cfg(not(unix))]
fn open_shell(_: TcpStream) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "/bin/sh n'existe que sous Unix"))
}

fn serve(mut client: TcpStream) -> io::Result<()> {
    client.write_all(b"Bonjour eni\n")?;
    let mut buf = [0u8; 1024];
    let n = client.peek(&mut buf)?;
    // Seul le mot est consommé : ce qui le suit dans le même envoi est pour le shell.
    let len = buf[..n].iter().position(|&b| b == b'\n').map_or(n, |i| i + 1);
    client.read_exact(&mut buf[..len])?;
    let word = &buf[..len];
    io::stdout().write_all(word.trim_ascii_end())?;
    println!();
    if word == b"root\n" {
        println!("on est dans root");
        return open_shell(client);
    }
    println!("on sort");
    let _ = client.write_all(b"on sort\n");
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() > 2 || args.get(1).is_some_and(|a| a.starts_with('-')) {
        eprintln!("{USAGE}");
        std::process::exit(1);
    }
    let address = args.get(1).map_or("127.0.0.1", String::as_str);
    let listener = match address.parse::<SocketAddr>() {
        Ok(addr) => TcpListener::bind(addr),
        Err(_) => TcpListener::bind((address, 1338)),
    }
    .expect("Impossible de démarrer le serveur");
    println!("En écoute sur {}", listener.local_addr().unwrap());
    let (client, addr) = listener.accept().expect("Erreur accept");
    println!("Connexion de {addr}");
    serve(client).expect("Session interrompue");
}
