use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn sans_dossier_ou_dossier_absent_l_outil_previent_et_n_envoie_rien() {
    // Dossier vide : même un outil qui parcourrait « . » n'aurait aucune empreinte à envoyer.
    let vide = Path::new(env!("CARGO_TARGET_TMPDIR")).join("script07_vide");
    fs::create_dir_all(&vide).unwrap();
    for (args, cause) in [(&[][..], "hash.cymru.com"), (&["absent"], "absent")] {
        let sortie = Command::new(env!("CARGO_BIN_EXE_script07_hash_scanner")).args(args).current_dir(&vide).output().unwrap();
        let erreurs = String::from_utf8_lossy(&sortie.stderr);
        assert_eq!(sortie.status.code(), Some(1), "{erreurs}");
        assert!(erreurs.contains(cause), "{erreurs}");
    }
    fs::remove_dir(&vide).unwrap();
}
