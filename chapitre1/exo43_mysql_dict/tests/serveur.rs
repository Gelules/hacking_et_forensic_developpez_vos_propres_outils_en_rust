//! Les tests ignorés exigent un serveur jetable :
//! MYSQL_URL=mysql://root:python@127.0.0.1 cargo test -p exo43_mysql_dict -- --ignored

use mysql::prelude::Queryable;
use mysql::Conn;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener};
use std::process::{Command, Output, Stdio};

/// Lance l'outil sur une base remplie par `sql`, avec un compte limité à une connexion, puis supprime les deux.
fn exo43(base: &str, sql: &str) -> Output {
    let url = std::env::var("MYSQL_URL").expect("MYSQL_URL");
    let (_, serveur) = url.split_once('@').unwrap();
    let mut admin = Conn::new(format!("{url}/?prefer_socket=false").as_str()).unwrap();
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
        "CREATE TABLE USER(id int, pseudo text, prix decimal(4,2), vu datetime);
         INSERT INTO USER VALUES (1, 'Administrateur', 12.5, '2012-01-02'), (2, 'Éléonore', NULL, NULL)",
    );
    assert!(sortie.status.success(), "{sortie:?}");
    assert_eq!(
        String::from_utf8_lossy(&sortie.stdout),
        "{id: 1, pseudo: 'Administrateur', prix: 12.50, vu: '2012-01-02 00:00:00'}\n{id: 2, pseudo: 'Éléonore', prix: NULL, vu: NULL}\n"
    );
}

#[test]
fn reste_sur_le_serveur_de_l_url() {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut outil = Command::new(env!("CARGO_BIN_EXE_exo43_mysql_dict"))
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
    assert!(String::from_utf8_lossy(&recu).contains("SELECT * FROM USER"), "{}", recu.escape_ascii());
}

#[test]
fn localhost_vise_ipv4() {
    // port fermé : l'erreur nomme l'adresse essayée, quel que soit le fichier hosts de la machine
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo43_mysql_dict")).arg("mysql://root@localhost:1/python_db").output().unwrap();
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("127.0.0.1:1"), "{sortie:?}");
}
