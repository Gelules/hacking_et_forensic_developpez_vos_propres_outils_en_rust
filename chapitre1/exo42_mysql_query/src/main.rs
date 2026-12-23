use mysql::*;
use mysql::prelude::*;

fn main() {
    // 127.0.0.1 et non localhost : mysql n'essaie que la première adresse d'un nom, souvent ::1
    let url = std::env::args().nth(1)
        .unwrap_or_else(|| "mysql://root:@127.0.0.1/python_db".into());
    let mut conn = Conn::new(url.as_str()).expect("Connexion impossible");
    // exec et non query : les nombres gardent leur type et s'affichent sans guillemets
    let rows: Vec<Row> = conn.exec("SELECT * FROM USER", ()).unwrap();
    for row in rows {
        let values: Vec<String> = row.unwrap().iter().map(|value| value.as_sql(false)).collect();
        println!("{}", values.join(" "));
    }
}
