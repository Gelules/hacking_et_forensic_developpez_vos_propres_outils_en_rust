//! Les tests ignorés exigent un serveur jetable, dont l'un change un moment le réglage global autocommit :
//! MYSQL_URL=mysql://root:python@127.0.0.1 cargo test -p exo44_mysql_insert -- --ignored

use mysql::prelude::Queryable;
use mysql::Conn;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener};
use std::process::{Command, Stdio};

#[test]
#[ignore = "exige un serveur, voir MYSQL_URL en tête de fichier"]
fn insertion_validee_et_toutes_les_lignes_affichees() {
    let url = std::env::var("MYSQL_URL").expect("MYSQL_URL");
    let (_, serveur) = url.split_once('@').unwrap();
    let mut admin = Conn::new(format!("{url}/?prefer_socket=false").as_str()).unwrap();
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

#[test]
#[ignore = "exige un serveur, voir MYSQL_URL en tête de fichier"]
fn id_de_tout_type_affiche() {
    let url = std::env::var("MYSQL_URL").expect("MYSQL_URL");
    let mut admin = Conn::new(format!("{url}/?prefer_socket=false").as_str()).unwrap();
    admin.query_drop(
        "CREATE DATABASE exo44_id; CREATE TABLE exo44_id.USER(id varchar(36), pseudo text);
         INSERT INTO exo44_id.USER VALUES ('123e4567-e89b-12d3-a456-426614174000', 'FaSm')",
    ).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo44_mysql_insert")).arg(format!("{url}/exo44_id")).output();
    admin.query_drop("DROP DATABASE exo44_id").unwrap();

    let sortie = sortie.unwrap();
    assert_eq!(
        String::from_utf8_lossy(&sortie.stdout),
        "123e4567-e89b-12d3-a456-426614174000 FaSm\nNULL Serge\n",
        "{sortie:?}"
    );
}

#[test]
fn reste_sur_le_serveur_de_l_url() {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut outil = Command::new(env!("CARGO_BIN_EXE_exo44_mysql_insert"))
        .arg(format!("mysql://root@{}/python_db?max_allowed_packet=1024", ecoute.local_addr().unwrap()))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut flux = ecoute.accept().unwrap().0;
    // accueil d'un serveur MySQL et connexion acceptée, puis plus aucune réponse
    flux.write_all(&[&b"\x22\0\0\0\x0a5\0"[..], &[0; 14], b"\x02", &[0; 16], b"\x07\0\0\x02\0\0\0\x02\0\0\0"].concat()).unwrap();
    flux.shutdown(Shutdown::Write).unwrap();
    let mut recu = vec![];
    flux.read_to_end(&mut recu).unwrap();
    outil.wait().unwrap();
    // sinon mysql demande d'abord @@socket, pour passer à la socket locale de ce chemin
    assert!(String::from_utf8_lossy(&recu).contains("INSERT INTO USER"), "{}", recu.escape_ascii());
}

#[test]
fn localhost_vise_ipv4() {
    // port fermé : l'erreur nomme l'adresse essayée, quel que soit le fichier hosts de la machine
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo44_mysql_insert")).arg("mysql://root@localhost:1/python_db").output().unwrap();
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("127.0.0.1:1"), "{sortie:?}");
}
