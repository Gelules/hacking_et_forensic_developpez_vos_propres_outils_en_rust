use std::process::{Command, Output};

fn lancer(hote: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo13_dns_tcp_only"))
        .arg(hote)
        .output()
        .unwrap()
}

#[test]
fn une_seule_entree_numerotee_par_adresse() {
    let sortie = lancer("127.0.0.1");
    assert_eq!(
        String::from_utf8_lossy(&sortie.stdout),
        "0 : 127.0.0.1\n"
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
