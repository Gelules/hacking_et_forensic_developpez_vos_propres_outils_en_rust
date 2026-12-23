use std::process::{Command, Output};

fn lancer(ip: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo14_reverse_dns"))
        .arg(ip)
        .output()
        .unwrap()
}

#[test]
fn affiche_le_nom_de_la_machine() {
    // 127.0.0.1 figure dans /etc/hosts, sous un nom propre à la machine : aucune requête DNS n'est émise.
    let sortie = lancer("127.0.0.1");
    let texte = String::from_utf8_lossy(&sortie.stdout);
    let nom = texte.strip_prefix("127.0.0.1 -> ").expect(&texte);
    assert!(!nom.starts_with("127."), "{texte}");
    assert_eq!(sortie.status.code(), Some(0));
}

#[test]
fn argument_qui_n_est_pas_une_adresse_code_1() {
    let sortie = lancer("localhost");
    assert!(sortie.stdout.is_empty());
    assert!(!sortie.stderr.is_empty());
    assert_eq!(sortie.status.code(), Some(1));
}
