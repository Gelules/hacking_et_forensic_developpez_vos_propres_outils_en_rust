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
    // exec et non query : les nombres gardent leur type et s'affichent sans guillemets
    let rows: Vec<Row> = conn.exec("SELECT * FROM USER", ()).unwrap();
    for row in rows {
        let values: Vec<String> = row.unwrap().iter().map(|value| value.as_sql(false)).collect();
        println!("{}", values.join(" "));
    }
}
