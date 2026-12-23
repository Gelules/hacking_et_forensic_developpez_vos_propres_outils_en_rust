use std::process::Command;

#[test]
fn nom_introuvable_code_1() {
    // Le domaine .invalid n'existe jamais (RFC 6761) : le résolveur répond sans émettre de requête.
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo17_dns_formatted"))
        .arg("nom.invalid")
        .output()
        .unwrap();
    let texte = String::from_utf8_lossy(&sortie.stdout);
    assert!(
        texte.contains("Résultats pour nom.invalid. (tous les types)"),
        "{texte}"
    );
    assert_eq!(sortie.status.code(), Some(1));
}
