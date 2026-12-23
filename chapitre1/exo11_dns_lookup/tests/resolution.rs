use std::process::{Command, Output};

fn lancer(hote: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo11_dns_lookup"))
        .arg(hote)
        .output()
        .unwrap()
}

#[test]
fn nom_resolu_code_0() {
    let sortie = lancer("127.0.0.1");
    assert_eq!(sortie.stdout, b"127.0.0.1: 127.0.0.1\n");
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
