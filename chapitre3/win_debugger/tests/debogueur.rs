//! Sous Linux : CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine cargo test --target x86_64-pc-windows-gnu -p win_debugger
//! La cible déboguée est cet exécutable de test lui-même, relancé sur le test ignoré `cible`.
#![cfg(windows)]

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::thread::{sleep, spawn, JoinHandle};
use std::time::{Duration, Instant};

/// Le programme débogué : la variable CIBLE choisit ce qu'il fait.
#[test]
#[ignore = "cible lancée par les autres tests"]
fn cible() {}

fn commande_cible() -> String {
    let exe = std::env::current_exe().unwrap();
    format!("\"{}\" cible --exact --ignored --nocapture", exe.display())
}

fn lit(mut flux: impl Read + Send + 'static) -> JoinHandle<String> {
    spawn(move || {
        let mut octets = Vec::new();
        flux.read_to_end(&mut octets).unwrap();
        String::from_utf8_lossy(&octets).into_owned()
    })
}

/// Attend la fin du programme ; rend sa sortie, ses erreurs et son code.
fn termine(mut programme: Child) -> (String, String, i32) {
    let sortie = lit(programme.stdout.take().unwrap());
    let erreurs = lit(programme.stderr.take().unwrap());
    let debut = Instant::now();
    let code = loop {
        if let Some(statut) = programme.try_wait().unwrap() {
            break statut.code().unwrap();
        }
        if debut.elapsed() > Duration::from_secs(20) {
            programme.kill().unwrap();
            panic!("le programme ne s'arrête pas");
        }
        sleep(Duration::from_millis(20));
    };
    (sortie.join().unwrap(), erreurs.join().unwrap(), code)
}

fn debogueur(args: &[&str], cible: &str) -> Child {
    Command::new(env!("CARGO_BIN_EXE_win_debugger"))
        .args(args)
        .env("CIBLE", cible)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn affiche_les_registres_du_processus_cree() {
    let (sortie, erreurs, code) = termine(debogueur(&["create", &commande_cible()], ""));
    for registre in ["RIP", "RSP", "RBP", "RAX", "RBX", "RCX", "RDX"] {
        assert!(sortie.contains(&format!("{registre}: 0x")), "{registre} absent : {sortie}{erreurs}");
    }
    assert!(!sortie.contains("RIP: 0x0000000000000000"), "{sortie}");
    assert_eq!(code, 0, "{sortie}{erreurs}");
}
