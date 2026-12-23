use postgres::{Client, NoTls};

fn main() {
    let connstr = std::env::args().nth(1)
        .unwrap_or_else(|| "host=localhost user=postgres dbname=python_db".into());
    let mut client = Client::connect(&connstr, NoTls).unwrap();
    let mut tx = client.transaction().unwrap();
    tx.execute("DELETE FROM eni_edition", &[]).unwrap();
    let rows = [(0, "zero"), (1, "Un"), (2, "Deux"), (3, "trois")];
    for (num, text) in &rows {
        tx.execute("INSERT INTO eni_edition VALUES ($1, $2)", &[num, text]).unwrap();
    }
    tx.commit().unwrap();
    println!("{} lignes insérées", rows.len());
}
