use std::process::Command;

#[test]
fn nom_introuvable_code_1() {
    // Le domaine .invalid n'existe jamais (RFC 6761) : le résolveur répond sans émettre de requête.
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo16_dns_authoritative"))
        .arg("nom.invalid")
        .output()
        .unwrap();
    assert!(sortie.stdout.is_empty());
    let message = String::from_utf8_lossy(&sortie.stderr);
    assert!(
        message.contains("serveur de noms pour nom.invalid."),
        "{message}"
    );
    assert_eq!(sortie.status.code(), Some(1));
}
