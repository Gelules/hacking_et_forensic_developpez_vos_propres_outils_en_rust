use mysql::*;
use mysql::prelude::*;

fn main() {
    let url = std::env::args().nth(1)
        .unwrap_or_else(|| "mysql://root:@localhost/test".into());
    let pool = Pool::new(url.as_str()).expect("Connexion impossible");
    let mut conn = pool.get_conn().unwrap();
    let rows: Vec<Row> = conn.query("SELECT * FROM USER").unwrap_or_default();
    for row in &rows {
        println!("{:?}", row);
    }
}
