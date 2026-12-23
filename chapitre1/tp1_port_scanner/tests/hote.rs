use std::process::Command;

fn scan(host: &str) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_tp1_port_scanner")).arg(host).output().unwrap();
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
        output.status.code(),
    )
}

#[test]
fn un_hote_injoignable_n_est_pas_un_hote_ferme() {
    // Le noyau refuse une connexion TCP vers l'adresse de diffusion, sans rien émettre.
    let (stdout, stderr, code) = scan("255.255.255.255");
    assert_eq!(stdout.matches("injoignable").count(), 11, "{stdout}");
    assert!(stderr.contains("Hôte injoignable"), "{stderr}");
    assert_eq!(code, Some(1));
}

#[test]
fn un_nom_inconnu_est_signale() {
    // Au-delà de 63 caractères, le nom est rejeté sans qu'aucune requête DNS ne parte.
    let (stdout, stderr, code) = scan(&"a".repeat(64));
    assert_eq!(stdout, "");
    assert!(stderr.contains("Hôte introuvable"), "{stderr}");
    assert_eq!(code, Some(1));
}
