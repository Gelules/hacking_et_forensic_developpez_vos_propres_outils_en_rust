use std::net::TcpListener;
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
fn un_hote_qui_repond_donne_le_code_0() {
    let (_, stderr, code) = scan("127.0.0.1");
    assert_eq!((stderr.as_str(), code), ("", Some(0)));
    // Si le port 8081 est déjà pris sur cette machine, il est ouvert aussi.
    let _listener = TcpListener::bind("127.0.0.1:8081");
    let (stdout, _, code) = scan("127.0.0.1");
    assert!(stdout.contains("[+] Port 8081 ouvert\n"), "{stdout}");
    assert_eq!(code, Some(0));
}

#[test]
fn un_hote_injoignable_n_est_pas_un_hote_ferme() {
    // Le noyau refuse une connexion TCP vers l'adresse de diffusion, sans rien émettre.
    let (stdout, stderr, code) = scan("255.255.255.255");
    let ports = [21, 22, 25, 53, 80, 139, 443, 1080, 3128, 8080, 8081];
    assert_eq!(stdout, ports.map(|port| format!("[?] Port {port} injoignable\n")).concat());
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
