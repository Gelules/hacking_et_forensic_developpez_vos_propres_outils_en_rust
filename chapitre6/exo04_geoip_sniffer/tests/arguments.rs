#![cfg(target_os = "linux")]
use std::process::Command;

/// Ces erreurs arrivent avant la capture : aucun droit particulier n'est nécessaire.
#[test]
fn arguments_refuses() {
    for (args, erreur) in [
        (&["lo"][..], "Usage"),
        (&["absente", "/absent.mmdb"], "« absente » introuvable"),
        (&["lo", "/absent.mmdb"], "/absent.mmdb: "),
    ] {
        let sortie = Command::new(env!("CARGO_BIN_EXE_exo04_geoip_sniffer")).args(args).output().unwrap();
        let erreurs = String::from_utf8(sortie.stderr).unwrap();
        assert!(sortie.status.code() == Some(1) && erreurs.contains(erreur), "{args:?} : {erreurs}");
    }
}
