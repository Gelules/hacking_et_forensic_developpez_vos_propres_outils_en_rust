use std::process::Command;

#[track_caller]
fn refuse(args: &[&str], erreur: &str) {
    let sortie = Command::new(env!("CARGO_BIN_EXE_exo05_ipv6_neighbor_spoof")).args(args).output().unwrap();
    let erreurs = String::from_utf8(sortie.stderr).unwrap();
    assert!(sortie.status.code() == Some(1) && erreurs.contains(erreur), "{args:?} : {erreurs}");
}

/// Ces erreurs arrivent avant l'ouverture de l'interface : aucun droit particulier n'est nécessaire.
#[test]
fn chaque_argument_verifie_a_sa_place() {
    let bons = ["absente", "00:00:00:00:00:0b", "fe80::1", "fe80::2", "00:00:00:00:00:0c", "5"];
    let erreurs = [
        "« x » introuvable",
        "Adresse MAC de la cible invalide : x",
        "Adresse IPv6 usurpée invalide : x",
        "Adresse IPv6 de la cible invalide : x",
        "Adresse MAC annoncée invalide : x",
        "Intervalle invalide : x",
    ];
    for (rang, erreur) in erreurs.into_iter().enumerate() {
        let mut args = bons;
        args[rang] = "x";
        refuse(&args, erreur);
    }
    refuse(&bons[..4], "Usage");
}
