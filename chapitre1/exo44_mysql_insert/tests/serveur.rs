//! Test sur un serveur jetable, dont il change un moment le réglage global autocommit :
//! MYSQL_URL=mysql://root:python@127.0.0.1 cargo test -p exo44_mysql_insert -- --ignored

use mysql::prelude::Queryable;
use mysql::Conn;
use std::process::Command;

#[test]
#[ignore = "exige un serveur, voir MYSQL_URL en tête de fichier"]
fn insertion_validee_et_toutes_les_lignes_affichees() {
    let url = std::env::var("MYSQL_URL").expect("MYSQL_URL");
    let (_, serveur) = url.split_once('@').unwrap();
    let mut admin = Conn::new(url.as_str()).unwrap();
    admin.query_drop(
        "CREATE DATABASE exo44; USE exo44; CREATE USER exo44 IDENTIFIED BY 'essai' WITH MAX_USER_CONNECTIONS 1;
         GRANT ALL ON exo44.* TO exo44;
         CREATE TABLE USER(id int auto_increment PRIMARY KEY, pseudo blob, ne_le date);
         INSERT INTO USER(pseudo) VALUES ('FaSm'), (NULL), (x'E974E9');
         SET GLOBAL autocommit=0",
    ).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo44_mysql_insert"))
        .arg(format!("mysql://exo44:essai@{serveur}/exo44"))
        .output();
    admin.query_drop("SET GLOBAL autocommit=1").unwrap();
    let serge: Vec<i32> = admin.query("SELECT id FROM USER WHERE pseudo = 'Serge'").unwrap();
    admin.query_drop("DROP DATABASE exo44; DROP USER exo44").unwrap();

    let sortie = sortie.unwrap();
    assert!(sortie.status.success(), "{sortie:?}");
    assert_eq!(sortie.stdout, b"1 FaSm\n2 NULL\n3 \xe9t\xe9\n4 Serge\n", "{sortie:?}");
    assert_eq!(serge, [4], "ligne absente pour une autre session");
}
