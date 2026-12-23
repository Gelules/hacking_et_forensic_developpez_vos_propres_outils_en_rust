//! Test sur un serveur jetable :
//! PG_DSN="host=127.0.0.1 user=postgres" cargo test -p exo49_postgres_fetchall -- --ignored

use postgres::{Client, NoTls};
use std::process::Command;

#[test]
#[ignore = "exige un serveur, voir PG_DSN en tête de fichier"]
fn null_distinct_d_une_chaine_vide() {
    let dsn = std::env::var("PG_DSN").expect("PG_DSN");
    let mut admin = Client::connect(&dsn, NoTls).unwrap();
    admin.batch_execute(
        "CREATE SCHEMA exo49;
         CREATE TABLE exo49.eni_edition (mon_num integer UNIQUE, ma_chaine varchar(30));
         INSERT INTO exo49.eni_edition VALUES (0, NULL), (1, ''), (NULL, 'Deux'), (3, 'trois')",
    ).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo49_postgres_fetchall"))
        .arg(format!("{dsn} options='-c search_path=exo49'"))
        .output();
    admin.batch_execute("DROP SCHEMA exo49 CASCADE").unwrap();

    let sortie = sortie.unwrap();
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "0 NULL\n1 \"\"\nNULL \"Deux\"\n3 \"trois\"\n", "{sortie:?}");
}
