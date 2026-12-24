#![cfg(target_os = "linux")]
use std::process::Command;

/// Ces erreurs arrivent avant la capture : aucun droit particulier n'est nécessaire.
#[test]
fn arguments_refuses() {
    for (args, erreur) in [
        (&[][..], "Usage"),
        (&["absente"], "« absente » introuvable"),
        (&["lo", "1,5"], "Délai invalide : 1,5"),
        (&["lo"], "lo n'a pas d'adresse MAC"),
    ] {
        let sortie = Command::new(env!("CARGO_BIN_EXE_exo04_rogue_ap_detect")).args(args).output().unwrap();
        let erreurs = String::from_utf8(sortie.stderr).unwrap();
        assert!(sortie.status.code() == Some(1) && erreurs.contains(erreur), "{args:?} : {erreurs}");
    }
}
