use std::process::Command;

#[test]
fn nom_introuvable_code_1() {
    // Le domaine .invalid n'existe jamais (RFC 6761) : le résolveur répond sans émettre de requête.
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo15_dns_query"))
        .arg("nom.invalid")
        .output()
        .unwrap();
    assert!(sortie.stdout.is_empty());
    let message = String::from_utf8_lossy(&sortie.stderr);
    assert!(
        message.contains("rien trouvé pour nom.invalid"),
        "{message}"
    );
    assert_eq!(sortie.status.code(), Some(1));
}

#[test]
fn enregistrements_affiches_code_0() {
    // Comme pour .invalid, hickory répond lui-même au nom localhost.
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo15_dns_query"))
        .arg("localhost")
        .output()
        .unwrap();
    let texte = String::from_utf8_lossy(&sortie.stdout);
    assert!(texte.starts_with("A     127.0.0.1\nAAAA  ::1\n"), "{texte}");
    assert_eq!(sortie.status.code(), Some(0));
}
