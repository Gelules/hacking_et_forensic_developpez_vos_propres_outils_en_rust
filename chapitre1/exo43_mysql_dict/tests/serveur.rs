//! Tests sur un serveur jetable :
//! MYSQL_URL=mysql://root:python@127.0.0.1 cargo test -p exo43_mysql_dict -- --ignored

use mysql::prelude::Queryable;
use mysql::Conn;
use std::process::{Command, Output};

/// Lance l'outil sur une base remplie par `sql`, avec un compte limité à une connexion, puis supprime les deux.
fn exo43(base: &str, sql: &str) -> Output {
    let url = std::env::var("MYSQL_URL").expect("MYSQL_URL");
    let (_, serveur) = url.split_once('@').unwrap();
    let mut admin = Conn::new(url.as_str()).unwrap();
    admin.query_drop(format!(
        "CREATE DATABASE {base}; USE {base}; CREATE USER {base} IDENTIFIED BY 'essai' WITH MAX_USER_CONNECTIONS 1;
         GRANT ALL ON {base}.* TO {base}; {sql}"
    )).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo43_mysql_dict"))
        .arg(format!("mysql://{base}:essai@{serveur}/{base}"))
        .output();
    admin.query_drop(format!("DROP DATABASE {base}; DROP USER {base}")).unwrap();
    sortie.unwrap()
}

#[test]
#[ignore = "exige un serveur, voir MYSQL_URL en tête de fichier"]
fn table_absente_signalee() {
    let sortie = exo43("exo43_absente", "");
    assert!(!sortie.status.success(), "{sortie:?}");
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("1146"), "{sortie:?}");
}

#[test]
#[ignore = "exige un serveur, voir MYSQL_URL en tête de fichier"]
fn valeurs_longues_entieres() {
    let sortie = exo43(
        "exo43_valeurs",
        "CREATE TABLE USER(id int auto_increment PRIMARY KEY, pseudo text, ne_le date);
         INSERT INTO USER(pseudo, ne_le) VALUES ('Administrateur', '2012-01-02'), ('Éléonore', NULL)",
    );
    assert!(sortie.status.success(), "{sortie:?}");
    assert_eq!(
        String::from_utf8_lossy(&sortie.stdout),
        "{id: '1', pseudo: 'Administrateur', ne_le: '2012-01-02'}\n{id: '2', pseudo: 'Éléonore', ne_le: NULL}\n"
    );
}
