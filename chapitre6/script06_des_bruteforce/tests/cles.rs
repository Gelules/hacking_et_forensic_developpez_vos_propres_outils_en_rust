use std::fs;
use std::path::Path;
use std::process::{Command, Output};

// Chiffrés produits par openssl enc -des-ecb -nopad à partir de ce texte en latin-1.
const CLAIR: &[u8] = b"la cl\xe9 est cach\xe9e ici 12";
const CHIFFRE_BONJOUR1: &str = "OQ5Rc2M6fHtOtZpvJ7bsk82j1z4GNdch";

fn essaie(nom: &str, cles: &[u8], chiffre: &str) -> Output {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("script06_{nom}"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("keys.txt"), cles).unwrap();
    let sortie = Command::new(env!("CARGO_BIN_EXE_script06_des_bruteforce")).arg(chiffre).current_dir(&dir).output().unwrap();
    fs::remove_dir_all(&dir).unwrap();
    sortie
}

fn trouve(cle: &str) -> Vec<u8> {
    [format!("DES({cle})=").as_bytes(), CLAIR, b"\n"].concat()
}

#[test]
fn cles_prises_en_octets() {
    for (cles, chiffre, affichee) in [
        (&b"\x80\x81\x82\x83\x84\x85\x86\x87\n"[..], "jLU+q9hi9M0Zg2VnqaSvv8hhnN5iHbaS", r"\x80\x81\x82\x83\x84\x85\x86\x87"),
        // clé complétée par des espaces, puis clé coupée au milieu d'un « é »
        (b"cle     \r\n", "MiFCsy3125RGNhzr9+YM69cuJkA0iWKm", "cle     "),
        ("secretaé\n".as_bytes(), "O/JR3hdKEOLX72ke95nrsHux5j67DGaa", r"secreta\xc3"),
        // clé dont le huitième octet est un retour chariot
        (b"motdepa\r\n", "JwXVJdzSe+hGzAMuaXV3AD2gDsujDr9z", r"motdepa\r"),
    ] {
        let sortie = essaie("octets", cles, chiffre);
        assert_eq!(sortie.stdout, trouve(affichee), "{}", String::from_utf8_lossy(&sortie.stderr));
        assert!(sortie.status.success());
    }
}

#[test]
fn tabulation_verticale_comptee_comme_un_blanc() {
    // « mot\x0bcle1 » : sept caractères sur huit sans elle, sous le seuil de 90 %
    let sortie = essaie("blancs", b"bonjour1\n", "3IQQ3xO09Eo=");
    assert_eq!(sortie.stdout, b"DES(bonjour1)=mot\x0bcle1\n");
}

#[test]
fn aucune_cle_au_dessus_du_seuil() {
    // « mot,cle1 » : sept caractères sur huit
    let sortie = essaie("seuil", b"bonjour1\n", "BCTJKaog80k=");
    assert_eq!((&sortie.stdout[..], sortie.status.code()), (&b""[..], Some(1)));
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("90 %"));
}

#[test]
fn argument_ou_keys_txt_absent() {
    for (arguments, erreur) in [(&[][..], "Usage: "), (&[CHIFFRE_BONJOUR1], "Fichier keys.txt requis: ")] {
        let sortie = Command::new(env!("CARGO_BIN_EXE_script06_des_bruteforce")).args(arguments).current_dir(env!("CARGO_TARGET_TMPDIR")).output().unwrap();
        assert!(sortie.stderr.starts_with(erreur.as_bytes()), "{}", String::from_utf8_lossy(&sortie.stderr));
        assert_eq!(sortie.status.code(), Some(1));
    }
}

#[test]
fn base64_sur_plusieurs_lignes() {
    let (debut, fin) = CHIFFRE_BONJOUR1.split_at(16);
    let sortie = essaie("lignes", b"azertyui\nbonjour1\n", &format!("{debut}\n {fin}\n"));
    assert_eq!(sortie.stdout, trouve("bonjour1"), "{}", String::from_utf8_lossy(&sortie.stderr));
}

#[test]
fn chiffre_inutilisable_refuse() {
    for (chiffre, erreur) in [
        ("OQ5Rc2M6fHtOtZpvJ7bsk82j1z4GNdc=", "Chiffré de 23 octets"),
        // plus rien une fois retiré ce qui n'est pas du base64, puis un bourrage manquant
        ("?", "Chiffré de 0 octets"),
        ("OQ5Rc2M6fHs", "Chiffré en base64 invalide"),
    ] {
        let sortie = essaie("tronque", b"bonjour1\n", chiffre);
        assert!(sortie.stderr.starts_with(erreur.as_bytes()), "{}", String::from_utf8_lossy(&sortie.stderr));
        assert_eq!((&sortie.stdout[..], sortie.status.code()), (&b""[..], Some(1)));
    }
}

#[test]
fn cle_trop_courte_signalee() {
    let sortie = essaie("courte", b"motdepa\n\n\r\nbonjour1\r\n", CHIFFRE_BONJOUR1);
    assert_eq!(sortie.stdout, trouve("bonjour1"));
    let erreurs = String::from_utf8_lossy(&sortie.stderr);
    assert_eq!(erreurs.lines().count(), 1, "{erreurs}");
    assert!(erreurs.contains("motdepa") && !sortie.status.success());
}
