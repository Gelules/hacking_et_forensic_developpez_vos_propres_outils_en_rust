use std::net::TcpListener;

fn main() {
    let listener = TcpListener::bind("0.0.0.0:5555").expect("Impossible de démarrer le serveur");
    println!("En attente de connexion sur le port 5555...");
    let (_, addr) = listener.accept().expect("Erreur accept");
    println!("Connexion de {addr}");
}
