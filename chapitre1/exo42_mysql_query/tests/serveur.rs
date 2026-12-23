//! Tests sur un serveur jetable :
//! MYSQL_URL=mysql://root:python@127.0.0.1 cargo test -p exo42_mysql_query -- --ignored

use mysql::prelude::Queryable;
use mysql::Conn;
use std::process::{Command, Output};

/// Lance l'outil sur une base remplie par `sql`, avec un compte limité à une connexion, puis supprime les deux.
fn exo42(base: &str, sql: &str) -> Output {
    let url = std::env::var("MYSQL_URL").expect("MYSQL_URL");
    let (_, serveur) = url.split_once('@').unwrap();
    let mut admin = Conn::new(url.as_str()).unwrap();
    admin.query_drop(format!(
        "CREATE DATABASE {base}; USE {base}; CREATE USER {base} IDENTIFIED BY 'essai' WITH MAX_USER_CONNECTIONS 1;
         GRANT ALL ON {base}.* TO {base}; {sql}"
    )).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo42_mysql_query"))
        .arg(format!("mysql://{base}:essai@{serveur}/{base}"))
        .output();
    admin.query_drop(format!("DROP DATABASE {base}; DROP USER {base}")).unwrap();
    sortie.unwrap()
}

#[test]
#[ignore = "exige un serveur, voir MYSQL_URL en tête de fichier"]
fn table_absente_signalee() {
    let sortie = exo42("exo42_absente", "");
    assert!(!sortie.status.success(), "{sortie:?}");
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("1146"), "{sortie:?}");
}

#[test]
#[ignore = "exige un serveur, voir MYSQL_URL en tête de fichier"]
fn null_et_octets_quelconques_affiches() {
    let sortie = exo42(
        "exo42_valeurs",
        "CREATE TABLE USER(id int auto_increment PRIMARY KEY, pseudo blob);
         INSERT INTO USER(pseudo) VALUES ('FaSm'), (NULL), (x'E974E9')",
    );
    assert!(sortie.status.success(), "{sortie:?}");
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "1 'FaSm'\n2 NULL\n3 0xE974E9\n");
}

#[test]
#[ignore = "exige un serveur, voir MYSQL_URL en tête de fichier"]
fn toutes_les_colonnes_affichees() {
    let sortie = exo42(
        "exo42_colonnes",
        "CREATE TABLE USER(id int, pseudo text, mail text); INSERT INTO USER VALUES (1, 'FaSm', 'a@b.test')",
    );
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "1 'FaSm' 'a@b.test'\n", "{sortie:?}");
}
