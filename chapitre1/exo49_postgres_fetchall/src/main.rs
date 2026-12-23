use postgres::{Client, NoTls};

fn main() {
    let connstr = std::env::args().nth(1)
        .unwrap_or_else(|| "host=localhost user=postgres dbname=python_db".into());
    let mut client = Client::connect(&connstr, NoTls).unwrap();
    let rows = client.query("SELECT * FROM eni_edition", &[]).unwrap();
    for row in &rows {
        let num: Option<i32> = row.get(0);
        let text: Option<String> = row.get(1);
        let num = num.map_or("NULL".into(), |n| n.to_string());
        let text = text.map_or("NULL".into(), |t| format!("{t:?}"));
        println!("{num} {text}");
    }
}
