use postgres::{Client, NoTls};

fn main() {
    let connstr = std::env::args().nth(1)
        .unwrap_or_else(|| "host=localhost user=postgres dbname=python_db".into());
    let client = Client::connect(&connstr, NoTls).expect("Connexion impossible");
    println!("Connexion réussie");
    drop(client);
}
