use std::net::TcpListener;

fn main() {
    let listener = TcpListener::bind("0.0.0.0:5555").expect("Impossible de démarrer le serveur");
    println!("Serveur en écoute sur le port 5555...");
    for stream in listener.incoming() {
        match stream {
            Ok(s) => println!("Client connecté: {:?}", s.peer_addr()),
            Err(e) => eprintln!("Erreur: {e}"),
        }
    }
}
