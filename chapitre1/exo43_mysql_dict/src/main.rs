use mysql::*;
use mysql::prelude::*;

fn main() {
    // 127.0.0.1 et non localhost : mysql n'essaie que la première adresse d'un nom, souvent ::1
    let url = std::env::args().nth(1)
        .unwrap_or_else(|| "mysql://root:@127.0.0.1/python_db".into());
    // sinon mysql quitte 127.0.0.1 pour la socket locale, celle d'un autre serveur si le port mène à un conteneur
    let opts = OptsBuilder::from_opts(Opts::from_url(&url).expect("URL invalide")).prefer_socket(false);
    let mut conn = Conn::new(opts).expect("Connexion impossible");
    // exec et non query : les nombres gardent leur type et s'affichent sans guillemets
    let rows: Vec<Row> = conn.exec("SELECT * FROM USER", ()).unwrap();
    for row in &rows {
        // {:?} couperait les valeurs à 8 octets
        let fields: Vec<String> = row.columns_ref().iter().enumerate()
            .map(|(i, column)| format!("{}: {}", column.name_str(), row[i].as_sql(false)))
            .collect();
        println!("{{{}}}", fields.join(", "));
    }
}
