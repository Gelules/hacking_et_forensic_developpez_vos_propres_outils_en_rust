use mysql::*;
use mysql::prelude::*;

fn main() {
    let url = std::env::args().nth(1)
        .unwrap_or_else(|| "mysql://root:@127.0.0.1/python_db".into());
    let opts = Opts::from_url(&url).expect("URL invalide");
    // mysql n'essaie que la première adresse d'un nom, souvent ::1 pour localhost
    let host = match &*opts.get_ip_or_hostname() { "localhost" => "127.0.0.1", host => host }.to_owned();
    // sinon mysql quitte 127.0.0.1 pour la socket locale, celle d'un autre serveur si le port mène à un conteneur
    let opts = OptsBuilder::from_opts(opts).ip_or_hostname(Some(host)).prefer_socket(false);
    let mut conn = Conn::new(opts).expect("Connexion impossible");
    // query et non exec, qui réécrit les dates, les heures et les DOUBLE
    let rows: Vec<Row> = conn.query("SELECT * FROM USER").unwrap();
    for row in &rows {
        // {:?} couperait les valeurs à 8 octets
        let fields: Vec<String> = row.columns_ref().iter().enumerate().map(|(i, column)| {
            let value = row[i].as_sql(false);
            let value = if column.column_type().is_numeric_type() { value.replace('\'', "") } else { value };
            format!("{}: {value}", column.name_str())
        }).collect();
        println!("{{{}}}", fields.join(", "));
    }
}
