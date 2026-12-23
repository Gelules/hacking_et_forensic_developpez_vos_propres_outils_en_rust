use std::net::TcpListener;

fn main() {
    let listener = TcpListener::bind("0.0.0.0:5555").expect("Impossible de démarrer le serveur");
    println!("Serveur en écoute sur le port 5555...");
    loop {
        match listener.accept() {
            Ok((_, addr)) => println!("Client connecté: {addr}"),
            Err(e) => eprintln!("Erreur: {e}"),
        }
    }
}
