//! Tests sur un serveur jetable :
//! PG_DSN="host=127.0.0.1 user=postgres" cargo test -p exo48_postgres_batch -- --ignored

use postgres::{Client, NoTls};
use std::process::Command;

/// Lance l'outil sur une table de deux lignes ; rend son succès et le contenu final de la table.
fn exo48(schema: &str, contrainte: &str) -> (bool, Vec<(i32, String)>) {
    let dsn = std::env::var("PG_DSN").expect("PG_DSN");
    let mut admin = Client::connect(&dsn, NoTls).unwrap();
    admin.batch_execute(&format!(
        "CREATE SCHEMA {schema};
         CREATE TABLE {schema}.eni_edition (mon_num integer UNIQUE, ma_chaine varchar(30) {contrainte});
         INSERT INTO {schema}.eni_edition VALUES (100, 'a'), (101, 'b')"
    )).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo48_postgres_batch"))
        .arg(format!("{dsn} options='-c search_path={schema}'"))
        .output();
    let lignes = admin.query(&format!("SELECT * FROM {schema}.eni_edition"), &[]).unwrap();
    admin.batch_execute(&format!("DROP SCHEMA {schema} CASCADE")).unwrap();
    (sortie.unwrap().status.success(), lignes.iter().map(|l| (l.get(0), l.get(1))).collect())
}

#[test]
#[ignore = "exige un serveur, voir PG_DSN en tête de fichier"]
fn troisieme_insert_refuse_la_table_reste_intacte() {
    let lignes = vec![(100, "a".into()), (101, "b".into())];
    assert_eq!(exo48("exo48_refus", "CHECK (ma_chaine <> 'Deux')"), (false, lignes));
}

#[test]
#[ignore = "exige un serveur, voir PG_DSN en tête de fichier"]
fn contenu_remplace_par_les_quatre_lignes() {
    let lignes = vec![(0, "zero".into()), (1, "Un".into()), (2, "Deux".into()), (3, "trois".into())];
    assert_eq!(exo48("exo48_remplace", ""), (true, lignes));
}
