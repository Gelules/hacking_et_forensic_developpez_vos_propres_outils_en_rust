#![cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MODIFICATION: u16 = 0x132;
const PRISE_DE_VUE: u16 = 0x9003;
const NUMERISATION: u16 = 0x9004;

/// Bloc IFD placé à la position `debut`, dont les textes le suivent. `lien` : position du bloc EXIF.
fn ifd(debut: u32, dates: &[(u16, &str)], lien: Option<u32>) -> Vec<u8> {
    let nombre = dates.len() + lien.iter().count();
    let textes = debut + 2 + 12 * nombre as u32 + 4;
    let mut bloc = (nombre as u16).to_le_bytes().to_vec();
    for (i, (etiquette, _)) in dates.iter().enumerate() {
        bloc.extend([etiquette.to_le_bytes(), 2u16.to_le_bytes()].concat());
        bloc.extend([20u32.to_le_bytes(), (textes + 20 * i as u32).to_le_bytes()].concat());
    }
    if let Some(position) = lien {
        bloc.extend([0x8769u16.to_le_bytes(), 4u16.to_le_bytes()].concat());
        bloc.extend([1u32.to_le_bytes(), position.to_le_bytes()].concat());
    }
    bloc.extend([0; 4]);
    for (_, date) in dates { bloc.extend([date.as_bytes(), b"\0"].concat()); }
    bloc
}

/// JPEG portant ces dates : celle de modification dans le bloc principal, les autres dans le bloc EXIF.
fn jpeg(dates: &[(u16, &str)]) -> Vec<u8> {
    let (principal, exif): (Vec<_>, Vec<_>) = dates.iter().copied().partition(|d| d.0 == MODIFICATION);
    let position = 8 + ifd(8, &principal, Some(0)).len() as u32;
    let tiff = [&b"II*\0\x08\0\0\0"[..], &ifd(8, &principal, Some(position)), &ifd(position, &exif, None)].concat();
    let taille = (2 + 6 + tiff.len() as u16).to_be_bytes();
    [&b"\xff\xd8\xff\xe1"[..], &taille, b"Exif\0\0", &tiff, b"\xff\xd9"].concat()
}

/// Dossier vide, propre à chaque test.
fn dossier(nom: &str) -> PathBuf {
    let dossier = Path::new(env!("CARGO_TARGET_TMPDIR")).join(nom);
    let _ = fs::remove_dir_all(&dossier);
    fs::create_dir(&dossier).unwrap();
    dossier
}

/// Sortie de l'outil, où le chemin du dossier devient « . ». Un tube nommé ne doit pas le bloquer : arrêt au bout de 5 s.
fn dates(dossier: &Path) -> (String, String, Option<i32>) {
    let Output { stdout, stderr, status } =
        Command::new("timeout").arg("5").arg(env!("CARGO_BIN_EXE_script20_photo_dates")).arg(dossier).output().unwrap();
    let texte = |octets| {
        let texte = String::from_utf8(octets).unwrap_or_else(|e| e.as_bytes().escape_ascii().to_string());
        texte.replace(dossier.to_str().unwrap(), ".")
    };
    (texte(stdout), texte(stderr), status.code())
}

#[test]
fn chaque_photo_a_sa_date_et_dit_laquelle() {
    let d = dossier("dates");
    fs::create_dir(d.join("sous")).unwrap();
    let toutes = [(MODIFICATION, "2015:01:01 01:01:01"), (PRISE_DE_VUE, "2012:02:02 02:02:02"), (NUMERISATION, "2012:03:03 03:03:03")];
    fs::write(d.join("a.JPG"), jpeg(&toutes)).unwrap();
    fs::write(d.join("b.jpg"), jpeg(&toutes[..2])).unwrap();
    fs::write(d.join("c.jpeg"), jpeg(&toutes[..1])).unwrap();
    // Ces deux photos ne doivent pas reprendre la date de la précédente, comme le faisait le script du livre.
    fs::write(d.join("d.jpg"), jpeg(&[])).unwrap();
    fs::write(d.join("e.jpg"), b"\xff\xd8\xff\xd9").unwrap();
    fs::write(d.join("sous/f.Jpg.old"), jpeg(&toutes)).unwrap();
    fs::write(d.join("sous/lisez-moi.txt"), "pas une photo").unwrap();
    let attendu = "./a.JPG
  DateTimeDigitized: 2012-03-03 03:03:03
./b.jpg
  DateTimeOriginal: 2012-02-02 02:02:02
./c.jpeg
  DateTime: 2015-01-01 01:01:01
./d.jpg
  (pas de date)
./e.jpg
  (pas de données EXIF)
./sous/f.Jpg.old
  DateTimeDigitized: 2012-03-03 03:03:03
";
    assert_eq!(dates(&d), (attendu.into(), String::new(), Some(0)));
}

#[test]
fn nom_non_utf8() {
    let d = dossier("nom");
    fs::write(d.join(OsStr::from_bytes(b"\xe9t\xe9.jpg")), jpeg(&[(NUMERISATION, "2012:03:03 03:03:03")])).unwrap();
    let attendu = r"./\xe9t\xe9.jpg\n  DateTimeDigitized: 2012-03-03 03:03:03\n";
    assert_eq!(dates(&d), (attendu.into(), String::new(), Some(0)));
}

#[test]
fn fichier_illisible_nomme_sans_arreter_le_parcours() {
    let d = dossier("illisible");
    fs::write(d.join("a.jpg"), "pas une image").unwrap();
    assert!(Command::new("mkfifo").arg(d.join("b.jpg")).status().unwrap().success());
    fs::write(d.join("c.jpg"), jpeg(&[(NUMERISATION, "2012:03:03 03:03:03")])).unwrap();
    let (affiche, erreurs, code) = dates(&d);
    assert_eq!(affiche, "./c.jpg\n  DateTimeDigitized: 2012-03-03 03:03:03\n");
    assert!(erreurs.contains("./a.jpg: ") && erreurs.contains("./b.jpg: "), "{erreurs}");
    assert_eq!(code, Some(1));
}

#[test]
fn date_lue_malgre_un_champ_abime() {
    let d = dossier("abime");
    // La position du texte de la première date sort du fichier.
    let mut photo = jpeg(&[(MODIFICATION, "2015:01:01 01:01:01"), (NUMERISATION, "2012:03:03 03:03:03")]);
    let debut_du_champ = 12 + 8 + 2;
    photo[debut_du_champ + 8..debut_du_champ + 12].copy_from_slice(&9999u32.to_le_bytes());
    fs::write(d.join("a.jpg"), photo).unwrap();
    let (affiche, erreurs, code) = dates(&d);
    assert_eq!(affiche, "./a.jpg\n  DateTimeDigitized: 2012-03-03 03:03:03\n");
    assert!(erreurs.starts_with("./a.jpg: "), "{erreurs}");
    assert_eq!(code, Some(1));
}

#[test]
fn dossier_absent() {
    let (affiche, erreurs, code) = dates(Path::new("/absent"));
    assert_eq!(affiche, "");
    assert!(!erreurs.is_empty());
    assert_eq!(code, Some(1));
}
