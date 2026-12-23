//! Sous Linux : CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine cargo test --target x86_64-pc-windows-gnu -p win_debugger
//! La cible déboguée est cet exécutable de test lui-même, relancé sur le test ignoré `cible`.
#![cfg(windows)]

use std::env::current_exe;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::thread::{sleep, spawn, JoinHandle};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::EXCEPTION_ACCESS_VIOLATION;
use windows::Win32::System::Diagnostics::Debug::*;

/// Le programme débogué : la variable CIBLE choisit ce qu'il fait.
#[test]
#[ignore = "cible lancée par les autres tests"]
fn cible() {
    match std::env::var("CIBLE").unwrap_or_default().as_str() {
        "silencieuse" => {
            sleep(Duration::from_secs(2));
            println!("cible : fin");
        }
        "famille" => {
            relance("").spawn().unwrap().wait().unwrap();
            // Ce second fils survit à son père
            drop(relance("silencieuse").spawn().unwrap());
        }
        "plantage" => plante(),
        "exception gérée" => {
            unsafe { AddVectoredExceptionHandler(1, Some(gestionnaire)) };
            plante();
        }
        "attachée" => {
            attend_debogueur(true);
            println!("cible : attachée");
            attend_debogueur(false);
            println!("cible : libre");
        }
        _ => {}
    }
}

fn plante() {
    unsafe { (0x10 as *mut u8).write_volatile(0) };
}

unsafe extern "system" fn gestionnaire(exception: *mut EXCEPTION_POINTERS) -> i32 {
    if (*(*exception).ExceptionRecord).ExceptionCode == EXCEPTION_ACCESS_VIOLATION {
        println!("cible : exception gérée");
        std::process::exit(0);
    }
    EXCEPTION_CONTINUE_SEARCH
}

fn attend_debogueur(present: bool) {
    let debut = Instant::now();
    while unsafe { IsDebuggerPresent() }.as_bool() != present {
        assert!(debut.elapsed() < Duration::from_secs(10), "débogueur attendu : {present}");
        sleep(Duration::from_millis(5));
    }
}

const ROLE: [&str; 4] = ["cible", "--exact", "--ignored", "--nocapture"];

fn relance(cible: &str) -> Command {
    let mut commande = Command::new(current_exe().unwrap());
    commande.args(ROLE).env("CIBLE", cible);
    commande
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

fn debogueur(args: &[&str], cible: &str) -> Command {
    let mut commande = Command::new(env!("CARGO_BIN_EXE_win_debugger"));
    commande.args(args).env("CIBLE", cible);
    commande.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    commande
}

/// Débogue la cible créée jusqu'à sa fin ; rend la sortie commune du débogueur et de la cible.
fn cree(cible: &str) -> String {
    let commande = format!("\"{}\" {}", current_exe().unwrap().display(), ROLE.join(" "));
    let (sortie, erreurs, code) = termine(debogueur(&["create", &commande], cible).spawn().unwrap());
    assert_eq!(code, 0, "{sortie}{erreurs}");
    sortie
}

#[test]
fn affiche_les_registres_du_processus_cree() {
    let sortie = cree("");
    for registre in ["RIP", "RSP", "RBP", "RAX", "RBX", "RCX", "RDX"] {
        assert!(sortie.contains(&format!("{registre}: 0x")), "{registre} absent : {sortie}");
    }
    assert!(!sortie.contains("RIP: 0x0000000000000000"), "{sortie}");
}

#[test]
fn attend_une_cible_silencieuse() {
    let sortie = cree("silencieuse");
    assert!(sortie.contains("cible : fin"), "{sortie}");
}

#[test]
fn suit_les_processus_fils_jusqu_au_dernier() {
    let sortie = cree("famille");
    assert!(sortie.contains("cible : fin"), "{sortie}");
}

#[test]
fn rend_a_la_cible_une_exception_qu_elle_gere() {
    let sortie = cree("exception gérée");
    assert!(sortie.contains("cible : exception gérée"), "{sortie}");
}

#[test]
fn signale_un_plantage_puis_s_arrete() {
    let sortie = cree("plantage");
    // Première puis seconde chance
    assert_eq!(sortie.matches("-> Access violation").count(), 2, "{sortie}");
}

#[test]
fn un_lancement_ou_un_attachement_impossible_est_une_erreur() {
    for (args, motif) in [
        (["create", r"C:\absent.exe"], "0x80070002"),
        (["attach", "4294967292"], "0x80070057"),
        (["attach", "abc"], "Usage"),
        (["autre", ""], "Usage"),
    ] {
        let (sortie, erreurs, code) = termine(debogueur(&args, "").spawn().unwrap());
        assert!(erreurs.contains(motif), "{args:?} : {sortie}{erreurs}");
        assert_ne!(code, 0, "{args:?}");
    }
}

#[test]
fn lance_un_programme_au_chemin_accentue() {
    let copie = std::env::temp_dir().join(format!("débogué_{}.exe", std::process::id()));
    std::fs::copy(current_exe().unwrap(), &copie).unwrap();
    let commande = format!("\"{}\" {}", copie.display(), ROLE.join(" "));
    let (sortie, erreurs, _) = termine(debogueur(&["create", &commande], "").spawn().unwrap());
    std::fs::remove_file(copie).unwrap();
    assert!(sortie.contains("Process exited"), "{sortie}{erreurs}");
}

/// Attache le débogueur à une cible, qui doit survivre à la fin du débogueur provoquée par `quitte`.
fn attache_puis(quitte: impl FnOnce(Child)) {
    let mut cible = relance("attachée").stdout(Stdio::piped()).spawn().unwrap();
    let mut lignes = BufReader::new(cible.stdout.take().unwrap()).lines().map(Result::unwrap);
    let pid = cible.id().to_string();
    let debogueur = debogueur(&["attach", &pid], "").stdin(Stdio::piped()).spawn().unwrap();
    assert!(lignes.any(|ligne| ligne == "cible : attachée"));
    quitte(debogueur);
    assert!(lignes.any(|ligne| ligne == "cible : libre"));
    assert!(cible.wait().unwrap().success());
}

#[test]
fn entree_detache_la_cible() {
    attache_puis(|mut debogueur| {
        debogueur.stdin.as_mut().unwrap().write_all(b"\n").unwrap();
        let (sortie, erreurs, code) = termine(debogueur);
        assert_eq!(code, 0, "{sortie}{erreurs}");
    });
}

#[test]
fn interrompre_le_debogueur_ne_tue_pas_la_cible_attachee() {
    attache_puis(|mut debogueur| debogueur.kill().unwrap());
}
