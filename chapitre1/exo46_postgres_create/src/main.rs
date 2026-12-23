use postgres::{Client, NoTls};

fn main() {
    let connstr = std::env::args().nth(1)
        .unwrap_or_else(|| "host=localhost user=postgres dbname=python_db".into());
    let mut client = Client::connect(&connstr, NoTls).unwrap();
    let mut tx = client.transaction().unwrap();
    tx.execute(
        "CREATE TABLE eni_edition (mon_num INTEGER UNIQUE, ma_chaine VARCHAR(30))",
        &[],
    ).unwrap();
    tx.execute("INSERT INTO eni_edition VALUES (0, NULL)", &[]).unwrap();
    tx.commit().unwrap();
    println!("Table créée et données insérées");
}
