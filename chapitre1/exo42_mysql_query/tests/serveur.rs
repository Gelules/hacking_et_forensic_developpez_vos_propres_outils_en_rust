//! Les tests ignorés exigent un serveur jetable :
//! MYSQL_URL=mysql://root:python@127.0.0.1 cargo test -p exo42_mysql_query -- --ignored

use mysql::prelude::Queryable;
use mysql::Conn;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener};
use std::process::{Command, Output, Stdio};

/// Lance l'outil sur une base remplie par `sql`, avec un compte limité à une connexion, puis supprime les deux.
fn exo42(base: &str, sql: &str) -> Output {
    let url = std::env::var("MYSQL_URL").expect("MYSQL_URL");
    let (_, serveur) = url.split_once('@').unwrap();
    let mut admin = Conn::new(format!("{url}/?prefer_socket=false").as_str()).unwrap();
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
    // une requête préparée réécrirait les trois dernières valeurs
    let sortie = exo42(
        "exo42_colonnes",
        "CREATE TABLE USER(id int, pseudo text, prix decimal(4,2), masse double, heure time, vu datetime);
         INSERT INTO USER VALUES (1, 'FaSm', 12.5, 1e30, '12:34:56', '2012-01-02')",
    );
    assert_eq!(
        String::from_utf8_lossy(&sortie.stdout),
        "1 'FaSm' 12.50 1e30 '12:34:56' '2012-01-02 00:00:00'\n",
        "{sortie:?}"
    );
}

#[test]
fn reste_sur_le_serveur_de_l_url() {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut outil = Command::new(env!("CARGO_BIN_EXE_exo42_mysql_query"))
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
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo42_mysql_query")).arg("mysql://root@localhost:1/python_db").output().unwrap();
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("127.0.0.1:1"), "{sortie:?}");
}
