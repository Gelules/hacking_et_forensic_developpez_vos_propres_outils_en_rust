use std::process::{Command, Output};

fn lancer(hote: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo12_dns_all_entries"))
        .arg(hote)
        .output()
        .unwrap()
}

#[test]
fn une_ligne_numerotee_par_adresse_et_protocole() {
    // La glibc donne trois entrées par adresse : TCP, UDP et RAW.
    let sortie = lancer("127.0.0.1");
    assert_eq!(
        String::from_utf8_lossy(&sortie.stdout),
        " 0: 127.0.0.1\n 1: 127.0.0.1\n 2: 127.0.0.1\n"
    );
    assert_eq!(sortie.status.code(), Some(0));
}

#[test]
fn echec_de_resolution_code_1() {
    // Une étiquette DNS dépasse 63 caractères : la libc refuse le nom sans émettre de requête.
    let sortie = lancer(&"a".repeat(64));
    assert!(sortie.stdout.is_empty());
    assert!(!sortie.stderr.is_empty());
    assert_eq!(sortie.status.code(), Some(1));
}
