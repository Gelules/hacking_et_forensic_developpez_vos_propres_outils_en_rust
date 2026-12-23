// Port de fuzzer_fichier.py (p. 178-181) - Fuzzer de fichiers
// Insère des données dans un fichier d'exemple, l'ouvre avec une application et enregistre ses plantages
// Windows uniquement : l'application est suivie avec l'API de débogage

fn main() {
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("Windows uniquement : ce fuzzer repère les plantages avec l'API de débogage.");
        std::process::exit(1);
    }

    #[cfg(target_os = "windows")]
    if let Err(e) = win::run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(target_os = "windows")]
mod win {
    use rand::seq::SliceRandom;
    use rand::Rng;
    use std::collections::HashSet;
    use std::path::Path;
    use std::time::{Duration, Instant};
    use std::{env, fs, mem};
    use windows::core::{Owned, PWSTR};
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::Threading::*;

    const USAGE: &str = "\
Usage: exo04_file_fuzzer -e <exécutable> -x <extension> [itérations]
  examples\\  fichiers de départ ; à chaque itération, l'un d'eux est modifié puis ouvert
  crashes\\   pour chaque plantage N : la synthèse crash-N, le fichier fautif N.<extension>
             et l'exemple dont il vient, N_orig.<extension>
Sans nombre d'itérations, le fuzzer continue jusqu'à Ctrl+C.
Seul le processus lancé est suivi, puis arrêté au bout de 4 s, pas ses processus fils.
L'option -n du livre, l'envoi d'un courriel, n'est pas portée.";

    const TEST_CASES: [&[u8]; 4] = [b"%s%n%s%n%s%n", b"\xff", b"\x00", b"A"];

    /// Une application encore ouverte après ce délai est arrêtée.
    const DELAY: Duration = Duration::from_secs(4);

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

    pub fn run() -> Result<()> {
        let (mut exe, mut ext, mut iterations) = (None, None, u32::MAX);
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-e" => exe = args.next(),
                "-x" => ext = args.next(),
                n => iterations = n.parse().map_err(|_| USAGE)?,
            }
        }
        let (Some(exe), Some(ext)) = (exe, ext) else {
            return Err(USAGE.into());
        };
        let ext = ext.trim_start_matches('.');

        let examples = fs::read_dir("examples")
            .map_err(|e| format!("Dossier examples : {e}"))?
            .map(|entry| Ok(entry?.path()))
            .collect::<Result<Vec<_>>>()?;
        let crashes_error = |e| format!("Dossier crashes : {e}");
        fs::create_dir_all("crashes").map_err(crashes_error)?;
        let mut rng = rand::thread_rng();
        let mut crashes = 0;

        for i in 0..iterations {
            let example = examples
                .choose(&mut rng)
                .ok_or("Le dossier examples est vide")?;
            let mut data = fs::read(example).map_err(|e| format!("{} : {e}", example.display()))?;
            mutate_file(&mut data, &mut rng);
            let fuzz_path = format!("fuzz_{i}.{ext}");
            fs::write(&fuzz_path, &data).map_err(|e| format!("{fuzz_path} : {e}"))?;

            println!("Itération {i} : {}", example.display());
            let crash = monitor_debugger(&exe, &fuzz_path);
            if let Err(e) = fs::remove_file(&fuzz_path) {
                eprintln!("{fuzz_path} n'est pas supprimé : {e}");
            }
            let Some(synopsis) = crash? else { continue };

            crashes += 1;
            // Ne pas écraser les plantages d'une campagne précédente
            let mut n = i;
            while Path::new(&format!("crashes/crash-{n}")).exists() {
                n += 1;
            }
            fs::copy(example, format!("crashes/{n}_orig.{ext}")).map_err(crashes_error)?;
            fs::write(format!("crashes/{n}.{ext}"), &data).map_err(crashes_error)?;
            fs::write(format!("crashes/crash-{n}"), &synopsis).map_err(crashes_error)?;
            let summary = synopsis.lines().next().unwrap_or_default();
            println!("  Plantage {n} : {summary}");
        }

        println!("{iterations} itération(s), {crashes} plantage(s)");
        Ok(())
    }

    fn mutate_file(data: &mut Vec<u8>, rng: &mut impl Rng) {
        let test_case = TEST_CASES[rng.gen_range(0..TEST_CASES.len())];
        let test_case = test_case.repeat(rng.gen_range(1..=1000));
        let offset = rng.gen_range(0..=data.len());
        data.splice(offset..offset, test_case);
    }

    /// Ouvre le fichier avec l'application et la suit jusqu'à sa fin ; rend la synthèse de son plantage éventuel.
    fn monitor_debugger(exe: &str, file: &str) -> Result<Option<String>> {
        unsafe {
            let mut si: STARTUPINFOW = mem::zeroed();
            si.cb = mem::size_of::<STARTUPINFOW>() as u32;
            let mut pi: PROCESS_INFORMATION = mem::zeroed();

            let command = format!("{exe} {file}\0");
            let mut command: Vec<u16> = command.encode_utf16().collect();
            CreateProcessW(
                None,
                PWSTR(command.as_mut_ptr()),
                None,
                None,
                false,
                DEBUG_ONLY_THIS_PROCESS,
                None,
                None,
                &si,
                &mut pi,
            )
            .map_err(|e| format!("Impossible de lancer {exe} : {e}"))?;
            let process = Owned::new(pi.hProcess);
            let _thread = Owned::new(pi.hThread);
            println!("  pid {}", pi.dwProcessId);

            let start = Instant::now();
            // Le chargeur de Windows déclenche une fois le premier, puis le second si la cible est en 32 bits
            let mut loader_breakpoints =
                HashSet::from([EXCEPTION_BREAKPOINT.0, STATUS_WX86_BREAKPOINT.0]);
            let mut event: DEBUG_EVENT = mem::zeroed();
            let mut crash = None;

            loop {
                if start.elapsed() > DELAY {
                    let _ = TerminateProcess(*process, 1);
                }
                match WaitForDebugEvent(&mut event, 100) {
                    // Rien pour l'instant ; passé deux délais, l'application ne se laisse pas arrêter
                    Err(_) if start.elapsed() < 2 * DELAY => continue,
                    result => result.map_err(|e| format!("Suivi de {exe} interrompu : {e}"))?,
                }

                let mut status = DBG_CONTINUE;
                match event.dwDebugEventCode {
                    EXCEPTION_DEBUG_EVENT => {
                        let record = &event.u.Exception.ExceptionRecord;
                        if !loader_breakpoints.remove(&record.ExceptionCode.0) {
                            // Rendue à l'application ; si elle ne la gère pas, l'exception revient
                            status = DBG_EXCEPTION_NOT_HANDLED;
                            if event.u.Exception.dwFirstChance == 0 {
                                crash = Some(crash_synopsis(event.dwThreadId, record));
                            }
                        }
                    }
                    CREATE_PROCESS_DEBUG_EVENT => {
                        let _ = CloseHandle(event.u.CreateProcessInfo.hFile);
                    }
                    LOAD_DLL_DEBUG_EVENT => {
                        let _ = CloseHandle(event.u.LoadDll.hFile);
                    }
                    _ => {}
                }
                ContinueDebugEvent(event.dwProcessId, event.dwThreadId, status)?;

                if event.dwDebugEventCode == EXIT_PROCESS_DEBUG_EVENT {
                    // D'ici là, l'application peut garder le fichier ouvert
                    WaitForSingleObject(*process, INFINITE);
                    return Ok(crash);
                }
            }
        }
    }

    unsafe fn crash_synopsis(tid: u32, record: &EXCEPTION_RECORD) -> String {
        let code = record.ExceptionCode;
        let mut synopsis = format!(
            "Exception 0x{:08x} en 0x{:016x}, thread {tid}\n",
            code.0, record.ExceptionAddress as usize
        );
        if code == EXCEPTION_ACCESS_VIOLATION {
            let access = match record.ExceptionInformation[0] {
                0 => "lecture",
                1 => "écriture",
                _ => "exécution",
            };
            let addr = record.ExceptionInformation[1];
            synopsis += &format!("Violation d'accès : {access} à l'adresse 0x{addr:016x}\n");
        }
        match registers(tid) {
            Ok(registers) => {
                for (name, value) in registers {
                    synopsis += &format!("{name}: 0x{value:016x}\n");
                }
            }
            Err(e) => synopsis += &format!("Registres illisibles : {e}\n"),
        }
        synopsis
    }

    /// winnt.h aligne CONTEXT sur 16 octets, windows 0.58 seulement sur 8.
    #[repr(align(16))]
    struct Context(CONTEXT);

    unsafe fn registers(tid: u32) -> Result<Vec<(&'static str, u64)>> {
        let thread = Owned::new(OpenThread(THREAD_ALL_ACCESS, false, tid)?);

        // N'aboutit que pour une cible 32 bits
        let mut c = WOW64_CONTEXT {
            ContextFlags: WOW64_CONTEXT_FULL,
            ..Default::default()
        };
        if Wow64GetThreadContext(*thread, &mut c).is_ok() {
            let registers = [
                ("EIP", c.Eip),
                ("ESP", c.Esp),
                ("EBP", c.Ebp),
                ("EAX", c.Eax),
                ("EBX", c.Ebx),
                ("ECX", c.Ecx),
                ("EDX", c.Edx),
                ("ESI", c.Esi),
                ("EDI", c.Edi),
            ];
            return Ok(registers.map(|(name, value)| (name, value.into())).into());
        }

        let mut context = Context(CONTEXT::default());
        let c = &mut context.0;
        c.ContextFlags = CONTEXT_FULL_AMD64;
        GetThreadContext(*thread, c)?;
        Ok(vec![
            ("RIP", c.Rip),
            ("RSP", c.Rsp),
            ("RBP", c.Rbp),
            ("RAX", c.Rax),
            ("RBX", c.Rbx),
            ("RCX", c.Rcx),
            ("RDX", c.Rdx),
            ("RSI", c.Rsi),
            ("RDI", c.Rdi),
            ("R8", c.R8),
            ("R9", c.R9),
            ("R10", c.R10),
            ("R11", c.R11),
            ("R12", c.R12),
            ("R13", c.R13),
            ("R14", c.R14),
            ("R15", c.R15),
        ])
    }
}
