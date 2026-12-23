use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn sans_dossier_l_outil_previent_et_n_envoie_rien() {
    // Dossier vide : même un outil qui parcourrait « . » n'aurait aucune empreinte à envoyer.
    let vide = Path::new(env!("CARGO_TARGET_TMPDIR")).join("script07_vide");
    fs::create_dir_all(&vide).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_script07_hash_scanner")).current_dir(&vide).output().unwrap();
    fs::remove_dir(&vide).unwrap();
    let erreurs = String::from_utf8_lossy(&sortie.stderr);
    assert_eq!(sortie.status.code(), Some(1), "{erreurs}");
    assert!(erreurs.contains("Usage") && erreurs.contains("hash.cymru.com"), "{erreurs}");
}
