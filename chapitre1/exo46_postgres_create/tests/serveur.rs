//! Test sur un serveur jetable :
//! PG_DSN="host=127.0.0.1 user=postgres" cargo test -p exo46_postgres_create -- --ignored

use postgres::{Client, NoTls};
use std::process::{Command, Output};

#[test]
#[ignore = "exige un serveur, voir PG_DSN en tête de fichier"]
fn cree_la_table_une_seule_fois() {
    let dsn = std::env::var("PG_DSN").expect("PG_DSN");
    let mut admin = Client::connect(&dsn, NoTls).unwrap();
    let exo46 = || -> Output {
        Command::new(env!("CARGO_BIN_EXE_exo46_postgres_create"))
            .arg(format!("{dsn} options='-c search_path=exo46'"))
            .output()
            .unwrap()
    };
    admin.batch_execute("CREATE SCHEMA exo46").unwrap();
    let premier = exo46();
    // xmin est le numéro de la transaction qui a créé la ligne, ou la table dans pg_class
    let lignes = admin.query(
        "SELECT mon_num, ma_chaine, c.xmin = e.xmin FROM exo46.eni_edition e, pg_class c
         WHERE c.oid = 'exo46.eni_edition'::regclass",
        &[],
    ).unwrap();
    let second = exo46();
    admin.batch_execute("DROP SCHEMA exo46 CASCADE").unwrap();

    assert!(premier.status.success(), "{premier:?}");
    let lignes: Vec<(i32, Option<String>, bool)> = lignes.iter().map(|l| (l.get(0), l.get(1), l.get(2))).collect();
    assert_eq!(lignes, [(0, None, true)], "création et insertion dans la même transaction");
    assert!(!second.status.success(), "{second:?}");
    assert!(second.stdout.is_empty() && String::from_utf8_lossy(&second.stderr).contains("42P07"), "{second:?}");
}
