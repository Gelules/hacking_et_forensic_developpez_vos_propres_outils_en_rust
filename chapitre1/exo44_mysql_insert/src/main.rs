use mysql::*;
use mysql::prelude::*;
use std::io::{stdout, Write};

fn main() {
    // 127.0.0.1 et non localhost : mysql n'essaie que la première adresse d'un nom, souvent ::1
    let url = std::env::args().nth(1)
        .unwrap_or_else(|| "mysql://root:@127.0.0.1/python_db".into());
    let mut conn = Conn::new(url.as_str()).expect("Connexion impossible");
    conn.exec_drop("INSERT INTO USER(pseudo) VALUE(?)", ("Serge",)).unwrap();
    conn.query_drop("COMMIT").unwrap();
    let rows: Vec<(i32, Option<Vec<u8>>)> = conn.query("SELECT id, pseudo FROM USER").unwrap();
    for (id, pseudo) in &rows {
        print!("{id} ");
        stdout().write_all(pseudo.as_deref().unwrap_or(b"NULL")).unwrap();
        println!();
    }
}
