//! Sous Linux : CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine cargo test --target x86_64-pc-windows-gnu -p win_debugger
//! La cible déboguée est cet exécutable de test lui-même, relancé sur le test ignoré `cible`.
#![cfg(windows)]

use std::env::current_exe;
use std::ffi::{c_char, c_int};
use std::io::{BufRead, BufReader, Lines, Read, Write};
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::Barrier;
use std::thread::{sleep, spawn, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::s;
use windows::Win32::Foundation::*;
use windows::Win32::System::Console::*;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

type Printf = unsafe extern "C" fn(*const c_char, ...) -> c_int;

/// Une variable seule dans sa page : rien d'autre ne touche la page surveillée.
/// Seul le second mot sert : un point d'arrêt sur le premier ne se déclenche que si sa longueur est respectée.
#[repr(align(4096))]
struct Page([AtomicU16; 2]);
const fn page() -> Page {
    Page([AtomicU16::new(0), AtomicU16::new(0)])
}
static ECRITE: Page = page();
static LUE: Page = page();
static GARDEE: [Page; 1000] = [const { page() }; 1000];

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
        "exceptions gérées" => unsafe {
            AddVectoredExceptionHandler(1, Some(gere));
            RaiseException(EXCEPTION_SINGLE_STEP.0 as u32, 0, None);
            RaiseException(EXCEPTION_GUARD_PAGE.0 as u32, 0, None);
            plante();
        },
        "présence" => println!("cible : débogueur présent : {}", debogueur_present()),
        // boucle_printf.py (p. 155), qui attend le débogueur et finit
        "boucle" => {
            let printf = affiche_les_adresses();
            attend(debogueur_present);
            for i in 0..4 {
                // wine se bloque si un registre de débogage se déclenche pendant un autre événement ;
                // d'un trait, le sommeil s'écoulerait pendant que le débogueur tient la cible arrêtée
                for _ in 0..40 {
                    sleep(Duration::from_millis(5));
                }
                utilise_tout(printf, i);
            }
            println!("cible : fin");
        }
        "foule" => {
            let printf = affiche_les_adresses();
            std::thread::scope(|threads| {
                for _ in 0..8 {
                    threads.spawn(|| {
                        attend(debogueur_present);
                        for _ in 0..100_000 {
                            assert_eq!(unsafe { printf(c"".as_ptr()) }, 0);
                        }
                    });
                }
            });
            println!("cible : fin");
        }
        "attachée" => {
            affiche_les_adresses();
            attend(debogueur_present);
            println!("cible : attachée");
            attend(|| !debogueur_present());
            println!("cible : fin");
        }
        // Ne touche aux points d'arrêt qu'une fois le débogueur parti. Pendant qu'il part, huit threads
        // de « parcourue » atteignent des pages gardées, et ceux de « tempête » en créent d'autres.
        // « gardienne » garde elle-même la première page avant qu'il arrive
        role @ ("piégée" | "parcourue" | "tempête" | "gardienne") => {
            if role == "gardienne" {
                let garde = PAGE_READWRITE | PAGE_GUARD;
                let page = GARDEE.as_ptr().cast();
                unsafe {
                    AddVectoredExceptionHandler(1, Some(gere));
                    VirtualProtect(page, 1, garde, &mut PAGE_PROTECTION_FLAGS(0)).unwrap();
                }
            }
            let printf = affiche_les_adresses();
            let nombre = match role {
                "parcourue" | "tempête" => 8,
                _ => 0,
            };
            let depart = &Barrier::new(nombre + 1);
            std::thread::scope(|threads| {
                for i in 0..nombre {
                    threads.spawn(move || {
                        depart.wait();
                        for page in GARDEE[2..].iter().skip(i).step_by(nombre) {
                            if role == "parcourue" {
                                page.0[1].store(1, Ordering::Relaxed);
                            } else {
                                spawn(|| ()).join().unwrap();
                            }
                        }
                    });
                }
                attend(|| unsafe { (printf as *const u8).read_volatile() } == 0xCC);
                println!("cible : attachée");
                depart.wait();
            });
            attend(|| !debogueur_present());
            utilise_tout(printf, 0);
            println!("cible : fin");
        }
        // Crée des threads sans cesse, avant même l'arrivée du débogueur
        "fileuse" => {
            affiche_les_adresses();
            let fini = AtomicBool::new(false);
            std::thread::scope(|threads| {
                for _ in 0..8 {
                    threads.spawn(|| {
                        while !fini.load(Ordering::Relaxed) {
                            spawn(|| ()).join().unwrap();
                        }
                    });
                }
                std::io::stdin().read_line(&mut String::new()).unwrap();
                fini.store(true, Ordering::Relaxed);
            });
            println!("cible : fin");
        }
        role @ ("abandonnée" | "sans INT3") => {
            // Comme un programme figé dans une DllMain, ne donne pas l'INT3 de l'attachement : DbgBreakPoint devient RET
            if role == "sans INT3" {
                unsafe {
                    let ntdll = LoadLibraryA(s!("ntdll.dll")).unwrap();
                    let int3 = GetProcAddress(ntdll, s!("DbgBreakPoint")).unwrap() as *mut u8;
                    let ecriture = PAGE_EXECUTE_READWRITE;
                    VirtualProtect(int3.cast(), 1, ecriture, &mut PAGE_PROTECTION_FLAGS(0))
                        .unwrap();
                    int3.write(0xC3);
                }
            }
            let printf = affiche_les_adresses();
            std::io::stdin().read_line(&mut String::new()).unwrap();
            utilise_tout(printf, 0);
            println!("cible : fin");
        }
        // Appuie sur Ctrl+C dans la console du débogueur
        "ctrl_c" => unsafe {
            let debogueur = std::env::var("DEBOGUEUR").unwrap();
            let _ = FreeConsole();
            AttachConsole(debogueur.parse().unwrap()).unwrap();
            SetConsoleCtrlHandler(None, true).unwrap();
            GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0).unwrap();
        },
        _ => {}
    }
}

fn debogueur_present() -> bool {
    unsafe { IsDebuggerPresent() }.as_bool()
}

fn plante() {
    unsafe { (0x10 as *mut u8).write_volatile(0) };
}

/// Ne gère que les exceptions provoquées par la cible : reprendre après un INT3 oublié ou une panique bouclerait.
unsafe extern "system" fn gere(exception: *mut EXCEPTION_POINTERS) -> i32 {
    let code = (*(*exception).ExceptionRecord).ExceptionCode;
    match code {
        EXCEPTION_SINGLE_STEP | EXCEPTION_GUARD_PAGE | EXCEPTION_ACCESS_VIOLATION => {}
        _ => return EXCEPTION_CONTINUE_SEARCH,
    }
    println!("cible : exception {:08x} gérée", code.0);
    if code == EXCEPTION_ACCESS_VIOLATION {
        std::process::exit(0);
    }
    EXCEPTION_CONTINUE_EXECUTION
}

/// Une exception due à un point d'arrêt ne doit jamais parvenir à la cible.
unsafe extern "system" fn refuse(exception: *mut EXCEPTION_POINTERS) -> i32 {
    let code = (*(*exception).ExceptionRecord).ExceptionCode;
    if [EXCEPTION_SINGLE_STEP, EXCEPTION_GUARD_PAGE].contains(&code) {
        println!("cible : exception {:08x} inattendue", code.0);
        std::process::exit(1);
    }
    EXCEPTION_CONTINUE_SEARCH
}

fn affiche_les_adresses() -> Printf {
    let printf: Printf = unsafe {
        AddVectoredExceptionHandler(0, Some(refuse));
        let msvcrt = LoadLibraryA(s!("msvcrt.dll")).unwrap();
        std::mem::transmute(GetProcAddress(msvcrt, s!("printf")).unwrap())
    };
    println!("{:p} {:p} {:p} {:p}", printf, &ECRITE, &LUE, &GARDEE);
    printf
}

fn utilise_tout(printf: Printf, i: u16) {
    let ecrits = unsafe { printf(c"iteration %d de la boucle\n".as_ptr(), i as c_int) };
    assert_eq!(ecrits, 25, "printf ne s'est pas exécuté normalement");
    for variable in [&ECRITE, &GARDEE[0], &GARDEE[1]] {
        variable.0[1].store(i, Ordering::Relaxed);
        assert_eq!(variable.0[1].load(Ordering::Relaxed), i);
    }
    assert_eq!(LUE.0[1].load(Ordering::Relaxed), 0);
}

fn attend(condition: impl Fn() -> bool) {
    let debut = Instant::now();
    while !condition() {
        if debut.elapsed().as_secs() >= 10 {
            println!("la cible attend en vain");
            // Une panique attendrait sans fin les threads arrêtés à la barrière
            std::process::exit(1);
        }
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
    // Un test peut avoir fermé la sortie
    let sortie = programme.stdout.take().map(lit);
    let erreurs = lit(programme.stderr.take().unwrap());
    let debut = Instant::now();
    let code = loop {
        if let Some(statut) = programme.try_wait().unwrap() {
            break statut.code().unwrap();
        }
        if debut.elapsed().as_secs() > 20 {
            programme.kill().unwrap();
            panic!("le programme ne s'arrête pas");
        }
        sleep(Duration::from_millis(20));
    };
    let sortie = sortie.map_or(String::new(), |sortie| sortie.join().unwrap());
    (sortie, erreurs.join().unwrap(), code)
}

/// Lance le débogueur sur `sujet`, les mots de `points` étant séparés par des espaces.
/// Il a sa propre console : un Ctrl+C n'y atteint que lui.
fn debogue(mode: &str, sujet: &str, points: &str, cible: &str) -> Child {
    Command::new(env!("CARGO_BIN_EXE_win_debugger"))
        .args([mode, sujet])
        .args(points.split_whitespace())
        .env("CIBLE", cible)
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Débogue la cible créée jusqu'à sa fin ; rend la sortie commune du débogueur et de la cible.
fn cree(cible: &str, points: &str) -> String {
    let exe = current_exe().unwrap();
    let commande = format!("\"{}\" {}", exe.display(), ROLE.join(" "));
    let (sortie, erreurs, code) = termine(debogue("create", &commande, points, cible));
    assert_eq!(code, 0, "{sortie}{erreurs}");
    sortie
}

/// Une cible déjà lancée, à laquelle s'attacher.
struct Cible {
    processus: Child,
    lignes: Lines<BufReader<ChildStdout>>,
    printf: usize,
    ecrite: usize,
    lue: usize,
    gardee: usize,
}

impl Cible {
    fn lance(role: &str) -> Self {
        let mut processus = relance(role)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lignes = BufReader::new(processus.stdout.take().unwrap()).lines();
        let adresses = lignes.find(|ligne| ligne.as_ref().unwrap().starts_with("0x"));
        let adresses: Vec<_> = adresses
            .unwrap()
            .unwrap()
            .split(' ')
            .map(|adresse| usize::from_str_radix(&adresse[2..], 16).unwrap())
            .collect();
        let [printf, ecrite, lue, gardee] = adresses[..] else {
            panic!("{adresses:x?}");
        };
        Self {
            processus,
            lignes,
            printf,
            ecrite,
            lue,
            gardee,
        }
    }

    fn attache(&self, points: &str) -> Child {
        debogue("attach", &self.processus.id().to_string(), points, "")
    }

    fn affiche(&mut self, message: &str) {
        let trouve = self.lignes.any(|ligne| ligne.unwrap() == message);
        assert!(trouve, "la cible n'a pas affiché « {message} »");
    }

    fn finit(mut self) {
        // « abandonnée », « fileuse » et « sans INT3 » n'attendent que cela
        drop(self.processus.stdin.take());
        self.affiche("cible : fin");
        assert!(self.processus.wait().unwrap().success());
    }

    /// Attache le débogueur jusqu'au bout ; rend sa sortie, ses erreurs et son code.
    fn attache_et_finit(self, points: &str) -> (String, String, i32) {
        let resultat = termine(self.attache(points));
        self.finit();
        resultat
    }
}

#[test]
fn affiche_les_registres_du_processus_cree() {
    let sortie = cree("", "");
    for registre in ["RIP", "RSP", "RBP", "RAX", "RBX", "RCX", "RDX"] {
        let ligne = format!("{registre}: 0x");
        assert!(sortie.contains(&ligne), "{registre} absent : {sortie}");
    }
    assert!(!sortie.contains("RIP: 0x0000000000000000"), "{sortie}");
}

#[test]
fn attend_une_cible_silencieuse() {
    let sortie = cree("silencieuse", "");
    assert!(sortie.contains("cible : fin"), "{sortie}");
}

#[test]
fn suit_les_processus_fils_jusqu_au_dernier() {
    let sortie = cree("famille", "");
    assert!(sortie.contains("cible : fin"), "{sortie}");
}

#[test]
fn rend_a_la_cible_les_exceptions_qu_elle_gere() {
    let sortie = cree("exceptions gérées", "");
    for code in ["80000004", "80000001", "c0000005"] {
        let ligne = format!("cible : exception {code} gérée");
        assert!(sortie.contains(&ligne), "{ligne} : {sortie}");
    }
}

#[test]
fn signale_un_plantage_puis_s_arrete() {
    let sortie = cree("plantage", "");
    // Première puis seconde chance
    assert_eq!(sortie.matches("-> Access violation").count(), 2, "{sortie}");
}

#[test]
fn un_lancement_ou_un_attachement_impossible_est_une_erreur() {
    let cmd_32_bits = r"C:\Windows\SysWOW64\cmd.exe /c exit";
    for (mode, sujet, points, motif) in [
        ("create", r"C:\absent.exe", "", "0x80070002"),
        ("attach", "4294967292", "", "0x80070057"),
        ("attach", "abc", "", "Usage"),
        ("autre", "", "", "Usage"),
        ("create", "x.exe", "bp", "Usage"),
        ("create", "x.exe", "bp printf", "Usage"),
        ("create", "x.exe", "hw 0x10 4 x", "Usage"),
        ("create", "x.exe", "hw 0x10 3 w", "Usage"),
        ("create", "x.exe", "mem 0x10 0", "Usage"),
        ("create", cmd_32_bits, "bp kernel32.dll!Beep", "64 bits"),
    ] {
        let (sortie, erreurs, code) = termine(debogue(mode, sujet, points, ""));
        let essai = format!("{mode} {sujet} {points}");
        assert!(erreurs.contains(motif), "{essai} : {sortie}{erreurs}");
        assert_ne!(code, 0, "{essai}");
    }
}

/// Comme un disque plein : la suite de la session est perdue, sans que personne ait demandé le départ.
#[test]
fn une_sortie_impossible_a_ecrire_est_une_erreur() {
    let exe = current_exe().unwrap();
    let commande = format!("\"{}\" {}", exe.display(), ROLE.join(" "));
    let resultat = Command::new(env!("CARGO_BIN_EXE_win_debugger"))
        .args(["create", &commande])
        .stdout(std::fs::File::open(&exe).unwrap())
        .output()
        .unwrap();
    let erreurs = String::from_utf8_lossy(&resultat.stderr);
    assert!(erreurs.contains("Session interrompue"), "{resultat:?}");
    assert_eq!(resultat.status.code(), Some(1), "{resultat:?}");
}

#[test]
fn lance_un_programme_au_chemin_accentue() {
    let copie = std::env::temp_dir().join(format!("débogué_{}.exe", std::process::id()));
    std::fs::copy(current_exe().unwrap(), &copie).unwrap();
    let commande = format!("\"{}\" {}", copie.display(), ROLE.join(" "));
    let (sortie, erreurs, _) = termine(debogue("create", &commande, "", ""));
    std::fs::remove_file(copie).unwrap();
    assert!(sortie.contains("Process exited"), "{sortie}{erreurs}");
}

/// mon_test5.py (p. 155) ; donné deux fois, le point d'arrêt garde l'octet d'origine.
#[test]
fn point_d_arret_logiciel_sur_printf() {
    let cible = Cible::lance("boucle");
    let arret = format!("addr=0x{:016x}\n  -> Point d'arrêt logiciel", cible.printf);
    let (sortie, erreurs, code) =
        cible.attache_et_finit("bp msvcrt.dll!printf bp msvcrt.dll!printf");
    assert_eq!(code, 0, "{sortie}{erreurs}");
    assert_eq!(sortie.matches(&arret).count(), 1, "{arret} : {sortie}");
}

/// mon_test6.py (p. 157) ; DR0 est pris par une fonction que la cible n'appelle pas.
#[test]
fn point_d_arret_materiel_sur_printf() {
    let cible = Cible::lance("boucle");
    let adresse = format!("addr=0x{:016x}", cible.printf);
    let arret = format!("{adresse}\n  -> Point d'arrêt matériel DR1 atteint");
    let (sortie, erreurs, code) =
        cible.attache_et_finit("hw kernel32.dll!Beep 1 x hw msvcrt.dll!printf 1 x");
    assert_eq!(code, 0, "{sortie}{erreurs}");
    assert_eq!(sortie.matches(&arret).count(), 1, "{arret} : {sortie}");
    assert_eq!(sortie.matches("atteint").count(), 1, "{sortie}");
}

/// Une lecture déclenche « rw », pas « w ». Un seul arrêt par session : wine se bloque s'ils se suivent de trop près.
#[test]
fn point_d_arret_materiel_en_ecriture_et_en_acces() {
    for condition in ["w", "rw"] {
        let cible = Cible::lance("boucle");
        let Cible { ecrite, lue, .. } = cible;
        let variable = if condition == "w" { ecrite } else { lue };
        let points = format!("hw {lue:#x} 4 w hw {variable:#x} 4 {condition}");
        let (sortie, erreurs, code) = cible.attache_et_finit(&points);
        assert_eq!(code, 0, "{sortie}{erreurs}");
        let arrets: Vec<_> = sortie.matches("matériel DR1 atteint").collect();
        assert_eq!(arrets.len(), 1, "{condition} : {sortie}");
        assert!(!sortie.contains("DR0 atteint"), "{condition} : {sortie}");
    }
}

#[test]
fn point_d_arret_memoire() {
    let cible = Cible::lance("boucle");
    // À cheval sur deux pages, sans commencer au début de la première ; celle de printf doit rester exécutable
    let zone = format!("mem {:#x} 200", cible.gardee + 4000);
    let points = format!("{zone} mem msvcrt.dll!printf 1");
    let arrets = [cible.gardee + 2, cible.gardee + 4098, cible.printf]
        .map(|acces| format!("  -> Page de garde : accès à 0x{acces:016x}"));
    let (sortie, erreurs, code) = cible.attache_et_finit(&points);
    assert_eq!(code, 0, "{sortie}{erreurs}");
    for arret in arrets {
        assert_eq!(sortie.matches(&arret).count(), 1, "{arret} : {sortie}");
    }
}

/// Le premier arrêt retire le point d'arrêt, que les autres threads ont déjà pu atteindre.
#[test]
fn plusieurs_threads_atteignent_le_meme_point_d_arret() {
    let cible = Cible::lance("foule");
    let (sortie, erreurs, code) = cible.attache_et_finit("bp msvcrt.dll!printf");
    assert_eq!(code, 0, "{sortie}{erreurs}");
    assert!(sortie.contains("logiciel atteint"), "{sortie}{erreurs}");
}

/// À la création, les threads n'existent pas encore quand les points d'arrêt sont posés.
#[test]
fn points_d_arret_dans_un_programme_cree() {
    for (points, arret) in [
        ("bp kernel32.dll!IsDebuggerPresent", "logiciel atteint"),
        ("hw kernel32.dll!IsDebuggerPresent 1 x", "DR0 atteint"),
    ] {
        let sortie = cree("présence", points);
        assert_eq!(sortie.matches(arret).count(), 1, "{sortie}");
        let reponse = "cible : débogueur présent : true";
        assert!(sortie.contains(reponse), "{sortie}");
    }
}

#[test]
fn un_point_d_arret_impossible_est_une_erreur_sans_effet_sur_la_cible() {
    // Il n'y a que quatre registres d'adresse ; le point d'arrêt logiciel déjà posé doit être retiré
    let trop = "bp msvcrt.dll!printf".to_string() + &" hw msvcrt.dll!printf 1 x".repeat(5);
    for (points, motif) in [
        ("bp msvcrt.dll!absente", "msvcrt.dll!absente"),
        ("bp winhttp.dll!WinHttpOpen", "winhttp.dll!WinHttpOpen"),
        ("bp 0x10", "0x10"),
        ("mem 0x10 4", "0x10"),
        ("hw 0x11 4 w", "0x11"),
        (&trop, "DR0 à DR3"),
    ] {
        let cible = Cible::lance("abandonnée");
        let (sortie, erreurs, code) = cible.attache_et_finit(points);
        assert!(erreurs.contains(motif), "{points} : {sortie}{erreurs}");
        assert_ne!(code, 0, "{points}");
        assert!(!sortie.contains("atteint"), "{points} : {sortie}");
    }
}

/// Fait partir le débogueur une fois ses points d'arrêt posés ; la cible doit finir comme s'il n'était pas venu.
fn detache(role: &str, depart: impl Fn(&Cible, &mut Child)) -> Cible {
    let mut cible = Cible::lance(role);
    let zone = format!("mem {:#x} {}", cible.gardee, size_of_val(&GARDEE));
    let points = format!("hw {:#x} 4 w {zone} bp msvcrt.dll!printf", cible.ecrite);
    let mut debogueur = cible.attache(&points);
    cible.affiche("cible : attachée");
    depart(&cible, &mut debogueur);
    let (sortie, erreurs, code) = termine(debogueur);
    assert_eq!(code, 0, "{sortie}{erreurs}");
    cible
}

fn entree(_: &Cible, debogueur: &mut Child) {
    let entree = debogueur.stdin.as_mut().unwrap();
    entree.write_all(b"\n").unwrap();
}

/// Des threads ont déjà atteint des pages gardées quand le débogueur retire ses points d'arrêt.
#[test]
fn entree_detache_la_cible_et_retire_les_points_d_arret() {
    detache("parcourue", entree).finit();
}

#[test]
fn laisse_a_la_cible_une_page_qu_elle_garde_deja() {
    let mut cible = detache("gardienne", entree);
    cible.affiche("cible : exception 80000001 gérée");
    cible.finit();
}

#[test]
fn ctrl_c_detache_la_cible_et_retire_les_points_d_arret() {
    let cible = detache("piégée", |_, debogueur| {
        let mut ctrl_c = relance("ctrl_c");
        let resultat = ctrl_c.env("DEBOGUEUR", debogueur.id().to_string()).output();
        let resultat = resultat.unwrap();
        assert!(resultat.status.success(), "{resultat:?}");
    });
    cible.finit();
}

/// Comme quand on quitte `win_debugger ... | more`
#[test]
fn une_sortie_fermee_detache_la_cible_et_retire_les_points_d_arret() {
    let cible = detache("tempête", |cible, debogueur| {
        drop(debogueur.stdout.take());
        // Le débogueur ne s'en aperçoit qu'à l'événement suivant
        let processus = HANDLE(cible.processus.as_raw_handle());
        unsafe { DebugBreakProcess(processus) }.unwrap();
    });
    cible.finit();
}

/// Lire les registres d'un thread que rien n'a encore annoncé bloque souvent wine.
#[test]
fn s_attache_a_une_cible_qui_cree_des_threads() {
    let cible = Cible::lance("fileuse");
    for _ in 0..10 {
        let mut debogueur = cible.attache("");
        entree(&cible, &mut debogueur);
        let (sortie, erreurs, code) = termine(debogueur);
        assert_eq!(code, 0, "{sortie}{erreurs}");
        assert!(sortie.contains("RIP: 0x"), "{sortie}{erreurs}");
    }
    cible.finit();
}

#[test]
fn s_attache_a_une_cible_dont_l_int3_ne_vient_pas() {
    let cible = Cible::lance("sans INT3");
    let points = format!("hw {:#x} 4 w bp msvcrt.dll!printf", cible.ecrite);
    let mut debogueur = cible.attache(&points);
    entree(&cible, &mut debogueur);
    let (sortie, erreurs, code) = termine(debogueur);
    assert_eq!(code, 0, "{sortie}{erreurs}");
    assert!(sortie.contains("RIP: 0x"), "{sortie}{erreurs}");
    assert_eq!(sortie.matches("Point d'arrêt posé").count(), 2, "{sortie}");
    cible.finit();
}

#[test]
fn une_sortie_fermee_fait_partir_sans_attendre_l_int3() {
    let cible = Cible::lance("sans INT3");
    let mut debogueur = cible.attache("bp msvcrt.dll!printf");
    // Les événements de l'attachement sont passés, et la seconde d'attente qui les suit court encore
    sleep(Duration::from_millis(900));
    drop(debogueur.stdout.take());
    let (_, erreurs, code) = termine(debogueur);
    assert_eq!(code, 0, "{erreurs}");
    cible.finit();
}

#[test]
fn interrompre_le_debogueur_ne_tue_pas_la_cible_attachee() {
    let mut cible = Cible::lance("attachée");
    let mut debogueur = cible.attache("");
    cible.affiche("cible : attachée");
    debogueur.kill().unwrap();
    debogueur.wait().unwrap();
    cible.finit();
}
