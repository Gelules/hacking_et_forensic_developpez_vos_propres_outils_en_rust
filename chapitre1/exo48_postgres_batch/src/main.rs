use postgres::{Client, NoTls};

fn main() {
    let connstr = std::env::args().nth(1)
        .unwrap_or_else(|| "host=localhost user=postgres dbname=python_db".into());
    let mut client = Client::connect(&connstr, NoTls).unwrap();
    client.execute("DELETE FROM eni_edition", &[]).unwrap();
    let rows = [(0, "zero"), (1, "Un"), (2, "Deux"), (3, "trois")];
    for (num, text) in &rows {
        client.execute("INSERT INTO eni_edition VALUES ($1, $2)", &[num, text]).unwrap();
    }
    println!("{} lignes insérées", rows.len());
}
