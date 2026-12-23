//! Sous Linux : CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine cargo test --target x86_64-pc-windows-gnu -p exo04_file_fuzzer
//! L'application attaquée est cet exécutable de test lui-même, relancé sur le test ignoré `cible`.
#![cfg(windows)]

use std::arch::asm;
use std::collections::HashSet;
use std::env::current_exe;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::{sleep, spawn, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::s;
use windows::Win32::System::Diagnostics::Debug::*;

/// L'application attaquée : la variable CIBLE et le fichier reçu choisissent ce qu'elle fait.
#[test]
#[ignore = "application lancée par les autres tests"]
fn cible() {
    let role = std::env::var("CIBLE").unwrap_or_default();
    let fichier = std::env::args().next_back().unwrap();
    println!("cible : {fichier}");
    match (role.as_str(), fichier.as_str()) {
        ("plantages", "fuzz_0.dat") => plante(),
        ("plantages", "fuzz_1.dat") => unsafe { asm!("ud2") },
        ("plantages", "fuzz_2.dat") => unsafe { asm!("int3") },
        ("plantages", "fuzz_3.dat") => {
            unsafe { AddVectoredExceptionHandler(1, Some(gere)) };
            plante();
        }
        ("plantages", "fuzz_4.dat") => {
            let mut fils = Command::new(current_exe().unwrap());
            assert!(fils.args(ROLE).status().unwrap().success());
            println!("cible : fils terminé");
        }
        ("copie", _) => {
            fs::copy(&fichier, format!("lu_{fichier}")).unwrap();
            plante();
        }
        // Comme notepad.exe (p. 181), avec en plus un événement de débogage de temps en temps
        ("ouverte", "fuzz_0.dat") => {
            let debut = Instant::now();
            while debut.elapsed() < Duration::from_millis(5500) {
                if debut.elapsed().as_secs() == 2 {
                    println!("cible : encore ouverte");
                }
                unsafe { OutputDebugStringA(s!("tic")) };
                sleep(Duration::from_millis(200));
            }
            plante();
        }
        ("ouverte", _) => sleep(Duration::from_secs(2)),
        _ => {}
    }
}

/// Dans l'ordre des valeurs que leur donne `plante`.
const REGISTRES: [&str; 14] = [
    "RAX", "RBX", "RCX", "RDX", "RSI", "RDI", "R8", "R9", "R10", "R11", "R12", "R13", "R14", "R15",
];

fn plante() {
    unsafe {
        asm!(
            "mov rax, 1",
            "mov rbx, 2",
            "mov rcx, 3",
            "mov rdx, 4",
            "mov rsi, 5",
            "mov rdi, 6",
            "mov r8, 7",
            "mov r9, 8",
            "mov r10, 9",
            "mov r11, 10",
            "mov r12, 11",
            "mov r13, 12",
            "mov r14, 13",
            "mov r15, 14",
            "mov byte ptr [r15], 0",
            options(noreturn)
        )
    }
}

unsafe extern "system" fn gere(_: *mut EXCEPTION_POINTERS) -> i32 {
    println!("cible : exception gérée");
    std::process::exit(0);
}

const ROLE: [&str; 4] = ["cible", "--exact", "--ignored", "--nocapture"];

fn commande(exe: &Path) -> String {
    format!("\"{}\" {}", exe.display(), ROLE.join(" "))
}

fn lit(mut flux: impl Read + Send + 'static) -> JoinHandle<String> {
    spawn(move || {
        let mut octets = Vec::new();
        flux.read_to_end(&mut octets).unwrap();
        String::from_utf8_lossy(&octets).into_owned()
    })
}

/// Attend la fin du fuzzer ; rend sa sortie, qui est aussi celle de la cible, ses erreurs et son code.
fn termine(mut fuzzer: Child) -> (String, String, i32) {
    let sortie = lit(fuzzer.stdout.take().unwrap());
    let erreurs = lit(fuzzer.stderr.take().unwrap());
    let debut = Instant::now();
    let code = loop {
        if let Some(statut) = fuzzer.try_wait().unwrap() {
            break statut.code().unwrap();
        }
        if debut.elapsed().as_secs() > 20 {
            fuzzer.kill().unwrap();
            panic!("le fuzzer ne s'arrête pas");
        }
        sleep(Duration::from_millis(20));
    };
    (sortie.join().unwrap(), erreurs.join().unwrap(), code)
}

/// Le répertoire de travail du fuzzer, supprimé à la fin du test.
struct Campagne(PathBuf);

impl Campagne {
    fn prepare(nom: &str, exemples: &[&[u8]]) -> Self {
        let dossier = std::env::temp_dir().join(format!("{nom}_{}", std::process::id()));
        fs::create_dir_all(dossier.join("examples")).unwrap();
        for (i, exemple) in exemples.iter().enumerate() {
            fs::write(dossier.join(format!("examples/{i}")), exemple).unwrap();
        }
        Self(dossier)
    }

    fn lance(&self, args: &[&str], cible: &str) -> (String, String, i32) {
        let fuzzer = Command::new(env!("CARGO_BIN_EXE_exo04_file_fuzzer"))
            .args(args)
            .env("CIBLE", cible)
            .current_dir(&self.0)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        termine(fuzzer.unwrap())
    }

    /// Lance le fuzzer contre la cible ; rend leur sortie commune.
    fn attaque(&self, cible: &str, iterations: &str) -> String {
        let commande = commande(&current_exe().unwrap());
        let args = ["-e", &commande, "-x", ".dat", iterations];
        let (sortie, erreurs, code) = self.lance(&args, cible);
        assert_eq!(code, 0, "{sortie}{erreurs}");
        sortie
    }

    fn lit(&self, fichier: &str) -> Vec<u8> {
        fs::read(self.0.join(fichier)).unwrap_or_else(|e| panic!("{fichier} : {e}"))
    }

    fn contient(&self, dossier: &str) -> Vec<String> {
        let mut noms: Vec<_> = fs::read_dir(self.0.join(dossier))
            .unwrap()
            .map(|entree| entree.unwrap().file_name().into_string().unwrap())
            .collect();
        noms.sort();
        noms
    }
}

impl Drop for Campagne {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn enregistre_chaque_plantage_et_poursuit() {
    let campagne = Campagne::prepare("plantages", &[b"exemple"]);
    let sortie = campagne.attaque("plantages", "5");
    // Les deux dernières itérations ne plantent pas
    assert!(sortie.contains("cible : exception gérée"), "{sortie}");
    assert!(sortie.contains("cible : fils terminé"), "{sortie}");
    assert!(sortie.contains("5 itération(s), 3 plantage(s)"), "{sortie}");
    let enregistres = "0.dat 0_orig.dat 1.dat 1_orig.dat 2.dat 2_orig.dat crash-0 crash-1 crash-2";
    let crashes = campagne.contient("crashes").join(" ");
    assert_eq!(crashes, enregistres, "{sortie}");
    assert_eq!(campagne.contient("."), ["crashes", "examples"]);

    let synthese = |n| String::from_utf8(campagne.lit(&format!("crashes/crash-{n}"))).unwrap();
    assert!(synthese(1).contains("0xc000001d"), "{}", synthese(1));
    assert!(synthese(2).contains("0x80000003"), "{}", synthese(2));
    let synthese = synthese(0);
    let suite = synthese.strip_prefix("Exception 0xc0000005 en ").unwrap();
    let rip = format!("RIP: {}\n", suite.split(',').next().unwrap());
    let acces = "écriture à l'adresse 0x000000000000000e\n".to_string();
    let registres = REGISTRES
        .iter()
        .zip(1..)
        .map(|(registre, valeur)| format!("{registre}: 0x{valeur:016x}\n"));
    for ligne in [rip, acces].into_iter().chain(registres) {
        assert!(synthese.contains(&ligne), "{ligne} : {synthese}");
    }
}

#[test]
fn lit_les_registres_d_une_application_32_bits() {
    let campagne = Campagne::prepare("32_bits", &[b"exemple"]);
    let commande = r"C:\Windows\SysWOW64\rundll32.exe kernel32.dll,DebugBreak";
    let (sortie, erreurs, code) = campagne.lance(&["-e", commande, "-x", "dat", "1"], "");
    assert_eq!(code, 0, "{sortie}{erreurs}");
    let synthese = String::from_utf8(campagne.lit("crashes/crash-0")).unwrap();
    assert!(synthese.contains("\nEIP: 0x00000000"), "{synthese}");
}

#[test]
fn arrete_au_bout_de_4_s_une_application_qui_reste_ouverte() {
    let campagne = Campagne::prepare("ouverte", &[b"exemple"]);
    let sortie = campagne.attaque("ouverte", "2");
    assert!(sortie.contains("cible : encore ouverte"), "{sortie}");
    assert!(sortie.contains("cible : fuzz_1.dat"), "{sortie}");
    // Encore vivante, la première instance planterait pendant la seconde itération
    assert!(campagne.contient("crashes").is_empty(), "{sortie}");
}

/// Retrouve le cas du livre inséré, combien de fois et à quelle position.
fn insertion(original: &[u8], mute: &[u8]) -> Option<(&'static [u8], usize, usize)> {
    let cas: [&[u8]; 4] = [b"%s%n%s%n%s%n", b"\xff", b"\x00", b"A"];
    cas.into_iter().find_map(|cas| {
        let fois = (mute.len() - original.len()) / cas.len();
        let position = (0..=original.len()).find(|&position| {
            let (avant, apres) = original.split_at(position);
            mute == [avant, &cas.repeat(fois), apres].concat()
        })?;
        (1..=1000).contains(&fois).then_some((cas, fois, position))
    })
}

/// file_picker() et mutate_file() (p. 179 et 180)
#[test]
fn insere_un_cas_du_livre_dans_un_exemple() {
    let octets: Vec<u8> = (0..=255).collect();
    let exemples: [&[u8]; 3] = [b"", b"du texte", &octets];
    let campagne = Campagne::prepare("insertion", &exemples);
    campagne.attaque("copie", "16");
    let mut originaux = HashSet::new();
    let (mut cas, mut fois, mut positions) = (HashSet::new(), HashSet::new(), HashSet::new());
    for n in 0..16 {
        let original = campagne.lit(&format!("crashes/{n}_orig.dat"));
        let mute = campagne.lit(&format!("crashes/{n}.dat"));
        let lu = campagne.lit(&format!("lu_fuzz_{n}.dat"));
        assert!(lu == mute, "la cible a lu autre chose que {n}.dat");
        assert!(exemples.contains(&&original[..]), "{original:?}");
        let insertion = insertion(&original, &mute);
        let insertion = insertion.unwrap_or_else(|| panic!("{n}.dat n'est pas une insertion"));
        cas.insert(insertion.0);
        fois.insert(insertion.1);
        positions.insert(insertion.2);
        originaux.insert(original);
    }
    // Le hasard ne choisirait 16 fois le même exemple qu'une fois sur 14 millions
    for tirages in [originaux.len(), cas.len(), fois.len(), positions.len()] {
        assert!(tirages > 1, "{cas:?} {fois:?} {positions:?}");
    }
}

#[test]
fn conserve_les_plantages_d_une_campagne_precedente() {
    let campagne = Campagne::prepare("suivante", &[b"exemple"]);
    campagne.attaque("plantages", "1");
    let premier = campagne.lit("crashes/0.dat");
    campagne.attaque("plantages", "1");
    assert!(campagne.lit("crashes/0.dat") == premier, "0.dat est écrasé");
    campagne.lit("crashes/crash-1");
}

#[test]
fn une_campagne_impossible_est_une_erreur() {
    let campagne = Campagne::prepare("impossible", &[b"exemple"]);
    let sans_exemple = Campagne::prepare("sans_exemple", &[]);
    let sans_dossier = Campagne::prepare("sans_dossier", &[]);
    fs::remove_dir(sans_dossier.0.join("examples")).unwrap();
    for (campagne, args, motif) in [
        (&campagne, r"-e C:\absent.exe -x dat 3", "0x80070002"),
        (&sans_exemple, r"-e C:\absent.exe -x dat", "examples"),
        (&sans_dossier, r"-e C:\absent.exe -x dat", "examples"),
        (&campagne, r"-e C:\absent.exe", "Usage"),
        (&campagne, "-x dat", "Usage"),
        (&campagne, r"-e C:\absent.exe -x dat -n", "Usage"),
    ] {
        let (sortie, erreurs, code) = campagne.lance(&args.split(' ').collect::<Vec<_>>(), "");
        assert!(erreurs.contains(motif), "{args} : {sortie}{erreurs}");
        assert_ne!(code, 0, "{args}");
        let fichiers = campagne.contient(".").concat();
        assert!(!fichiers.contains("fuzz"), "{args} : {fichiers}");
    }
}

#[test]
fn lance_une_application_au_chemin_accentue() {
    let campagne = Campagne::prepare("accentué", &[b"exemple"]);
    let copie = campagne.0.join("é.exe");
    fs::copy(current_exe().unwrap(), &copie).unwrap();
    let args = ["-e", &commande(&copie), "-x", "dat", "1"];
    let (sortie, erreurs, code) = campagne.lance(&args, "");
    assert_eq!(code, 0, "{sortie}{erreurs}");
    assert!(sortie.contains("cible : fuzz_0.dat"), "{sortie}");
}
