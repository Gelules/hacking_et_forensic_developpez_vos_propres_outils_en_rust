use mysql::*;
use mysql::prelude::*;

fn main() {
    // 127.0.0.1 et non localhost : mysql n'essaie que la première adresse d'un nom, souvent ::1
    let url = std::env::args().nth(1)
        .unwrap_or_else(|| "mysql://root:@127.0.0.1/python_db".into());
    let mut conn = Conn::new(url.as_str()).expect("Connexion impossible");
    let rows: Vec<(i32, Value)> = conn.query("SELECT id, pseudo FROM USER").unwrap();
    for (id, pseudo) in &rows {
        println!("{id} {}", pseudo.as_sql(false));
    }
}
