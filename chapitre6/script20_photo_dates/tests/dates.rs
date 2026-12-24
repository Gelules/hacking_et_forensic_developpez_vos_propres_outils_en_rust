#![cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MODIFICATION: u16 = 0x132;
const PRISE_DE_VUE: u16 = 0x9003;
const NUMERISATION: u16 = 0x9004;
/// Place du premier champ du bloc principal dans un fichier fait par `jpeg`.
const PREMIER_CHAMP: usize = 12 + 8 + 2;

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
    fs::create_dir(d.join("0.jpg")).unwrap();
    let toutes = [(MODIFICATION, "2015:01:01 01:01:01"), (PRISE_DE_VUE, "2012:02:02 02:02:02"), (NUMERISATION, "2012:03:03 03:03:03")];
    fs::write(d.join("a.JPG"), jpeg(&toutes)).unwrap();
    fs::write(d.join("b.jpg"), jpeg(&toutes[..2])).unwrap();
    fs::write(d.join("c.jpeg"), jpeg(&toutes[..1])).unwrap();
    // Le script du livre reprenait la date précédente pour d.jpg et s'arrêtait sur e.jpg.
    fs::write(d.join("d.jpg"), jpeg(&[])).unwrap();
    fs::write(d.join("e.jpg"), b"\xff\xd8\xff\xd9").unwrap();
    symlink("a.JPG", d.join("f.jpg")).unwrap();
    fs::write(d.join("0.jpg/g.Jpg.old"), jpeg(&toutes)).unwrap();
    fs::write(d.join("0.jpg/lisez-moi.txt"), "pas une photo").unwrap();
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
./f.jpg
  DateTimeDigitized: 2012-03-03 03:03:03
./0.jpg/g.Jpg.old
  DateTimeDigitized: 2012-03-03 03:03:03
";
    assert_eq!(dates(&d), (attendu.into(), String::new(), Some(0)));
}

#[test]
fn date_inconnue_ou_hors_du_bloc_exif() {
    let d = dossier("inconnue");
    // Date inconnue : des blancs selon la norme EXIF, des zéros selon certains logiciels.
    for (nom, inconnue) in [("a.jpg", "    :  :     :  :  "), ("b.jpg", "0000:00:00 00:00:00")] {
        fs::write(d.join(nom), jpeg(&[(PRISE_DE_VUE, "2012:02:02 02:02:02"), (NUMERISATION, inconnue)])).unwrap();
    }
    fs::write(d.join("c.jpg"), jpeg(&[(NUMERISATION, "0000:00:00 00:00:00")])).unwrap();
    // Date de numérisation rangée dans le bloc principal, comme le fait Pillow.
    let mut photo = jpeg(&[(MODIFICATION, "2012:03:03 03:03:03")]);
    photo[PREMIER_CHAMP..][..2].copy_from_slice(&NUMERISATION.to_le_bytes());
    fs::write(d.join("d.jpg"), photo).unwrap();
    // Seule la vignette est datée : le lien vers le bloc EXIF devient celui vers son bloc à elle.
    let mut photo = jpeg(&[(NUMERISATION, "2012:03:03 03:03:03")]);
    photo[PREMIER_CHAMP..][..2].copy_from_slice(&0x100u16.to_le_bytes());
    photo.copy_within(PREMIER_CHAMP + 8..PREMIER_CHAMP + 12, PREMIER_CHAMP + 12);
    fs::write(d.join("e.jpg"), photo).unwrap();
    let attendu = "./a.jpg
  DateTimeOriginal: 2012-02-02 02:02:02
./b.jpg
  DateTimeOriginal: 2012-02-02 02:02:02
./c.jpg
  (pas de date)
./d.jpg
  DateTimeDigitized: 2012-03-03 03:03:03
./e.jpg
  (pas de date)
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
    // Avant le sous-dossier fermé, qui donne lui aussi le code 1.
    assert_eq!(dates(&d).2, Some(1));
    // Un sous-dossier fermé, puis un autre ; root ouvre quand même le premier.
    for sous in ["x", "y"] { fs::create_dir(d.join(sous)).unwrap(); }
    fs::copy(d.join("c.jpg"), d.join("y/z.jpg")).unwrap();
    let droits = |mode| fs::set_permissions(d.join("x"), fs::Permissions::from_mode(mode)).unwrap();
    droits(0o000);
    let (affiche, erreurs, code) = dates(&d);
    droits(0o755);
    let date = "  DateTimeDigitized: 2012-03-03 03:03:03";
    assert_eq!(affiche, format!("./c.jpg\n{date}\n./y/z.jpg\n{date}\n"));
    assert!(erreurs.contains("./a.jpg: ") && erreurs.contains("./b.jpg: "), "{erreurs}");
    assert_eq!(code, Some(1));
}

#[test]
fn date_lue_malgre_un_champ_abime() {
    let d = dossier("abime");
    // La position du texte de la première date sort du fichier.
    let mut photo = jpeg(&[(MODIFICATION, "2015:01:01 01:01:01"), (NUMERISATION, "2012:03:03 03:03:03")]);
    photo[PREMIER_CHAMP + 8..][..4].copy_from_slice(&9999u32.to_le_bytes());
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
