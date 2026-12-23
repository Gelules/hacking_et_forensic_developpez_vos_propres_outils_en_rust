use mysql::*;
use mysql::prelude::*;

fn main() {
    let url = std::env::args().nth(1)
        .unwrap_or_else(|| "mysql://root:@localhost/python_db".into());
    let pool = Pool::new(url.as_str()).expect("Connexion impossible");
    let mut conn = pool.get_conn().unwrap();
    conn.exec_drop("INSERT INTO USER(pseudo) VALUE(?)", ("Serge",)).unwrap();
    let rows: Vec<(i32, String)> = conn.query("SELECT * FROM USER").unwrap();
    for (id, pseudo) in &rows {
        println!("{id} {pseudo}");
    }
}
