//! Tests sur un serveur jetable :
//! PG_DSN="host=127.0.0.1 user=postgres" cargo test -p exo47_postgres_transaction -- --ignored

use postgres::{Client, NoTls};
use std::process::Command;

/// Lance l'outil sur une table de deux lignes ; rend son succès et le contenu final de la table.
fn exo47(schema: &str, contrainte: &str) -> (bool, Vec<(i32, Option<String>)>) {
    let dsn = std::env::var("PG_DSN").expect("PG_DSN");
    let mut admin = Client::connect(&dsn, NoTls).unwrap();
    admin.batch_execute(&format!(
        "CREATE SCHEMA {schema};
         CREATE TABLE {schema}.eni_edition (mon_num integer UNIQUE, ma_chaine varchar(30) {contrainte});
         INSERT INTO {schema}.eni_edition VALUES (1, 'a'), (2, 'b')"
    )).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo47_postgres_transaction"))
        .arg(format!("{dsn} options='-c search_path={schema}'"))
        .output();
    let lignes = admin.query(&format!("SELECT * FROM {schema}.eni_edition"), &[]).unwrap();
    admin.batch_execute(&format!("DROP SCHEMA {schema} CASCADE")).unwrap();
    (sortie.unwrap().status.success(), lignes.iter().map(|l| (l.get(0), l.get(1))).collect())
}

#[test]
#[ignore = "exige un serveur, voir PG_DSN en tête de fichier"]
fn insert_refuse_la_table_reste_intacte() {
    let lignes = vec![(1, Some("a".into())), (2, Some("b".into()))];
    assert_eq!(exo47("exo47_refus", "NOT NULL"), (false, lignes));
}

#[test]
#[ignore = "exige un serveur, voir PG_DSN en tête de fichier"]
fn contenu_remplace_par_une_ligne() {
    assert_eq!(exo47("exo47_remplace", ""), (true, vec![(0, None)]));
}
