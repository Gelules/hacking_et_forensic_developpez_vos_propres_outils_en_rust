// Port of Fuzzer_fichier.py - File format fuzzer
// Mutates bytes in a file template and launches a target application to detect crashes
// Windows-specific: uses Debug API to monitor for access violations

fn main() {
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("This file format fuzzer requires Windows (uses Debug API for crash detection).");
        eprintln!("It would:");
        eprintln!("  1. Read a template file");
        eprintln!("  2. Mutate random bytes");
        eprintln!("  3. Launch target app with the mutated file");
        eprintln!("  4. Monitor for crashes via WaitForDebugEvent");
        std::process::exit(1);
    }

    #[cfg(target_os = "windows")]
    win::run();
}

#[cfg(target_os = "windows")]
mod win {
    use rand::Rng;
    use std::env;
    use std::fs;
    use std::mem;
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::Threading::*;

    pub fn run() {
        let args: Vec<String> = env::args().collect();
        if args.len() < 4 {
            eprintln!("Usage: exo04_file_fuzzer <template_file> <target_exe> <iterations>");
            std::process::exit(1);
        }

        let template = fs::read(&args[1]).expect("Failed to read template");
        let target_exe = &args[2];
        let iterations: u32 = args[3].parse().expect("Invalid iteration count");

        let mut rng = rand::thread_rng();

        for i in 0..iterations {
            let mut data = template.clone();
            let num_mutations = rng.gen_range(1..=10);
            for _ in 0..num_mutations {
                let pos = rng.gen_range(0..data.len());
                data[pos] = rng.gen();
            }

            let fuzz_path = format!("fuzz_{i}.tmp");
            fs::write(&fuzz_path, &data).expect("Failed to write fuzzed file");

            unsafe {
                let mut si: STARTUPINFOA = mem::zeroed();
                si.cb = mem::size_of::<STARTUPINFOA>() as u32;
                let mut pi: PROCESS_INFORMATION = mem::zeroed();

                let cmd = std::ffi::CString::new(format!("{target_exe} {fuzz_path}")).unwrap();
                let result = CreateProcessA(
                    None,
                    windows::core::PSTR(cmd.as_ptr() as *mut u8),
                    None,
                    None,
                    false,
                    DEBUG_PROCESS,
                    None,
                    None,
                    &si,
                    &mut pi,
                );

                if result.is_err() {
                    continue;
                }

                let mut event: DEBUG_EVENT = mem::zeroed();
                let mut crashed = false;

                loop {
                    if WaitForDebugEvent(&mut event, 5000).is_err() {
                        break;
                    }

                    if event.dwDebugEventCode == EXCEPTION_DEBUG_EVENT {
                        let code = event.u.Exception.ExceptionRecord.ExceptionCode;
                        if code == EXCEPTION_ACCESS_VIOLATION {
                            println!("CRASH at iteration {i}! Fuzzed file: {fuzz_path}");
                            crashed = true;
                        }
                    }

                    if event.dwDebugEventCode == EXIT_PROCESS_DEBUG_EVENT {
                        let _ = ContinueDebugEvent(
                            event.dwProcessId,
                            event.dwThreadId,
                            DBG_CONTINUE,
                        );
                        break;
                    }

                    let _ = ContinueDebugEvent(
                        event.dwProcessId,
                        event.dwThreadId,
                        DBG_CONTINUE,
                    );
                }

                let _ = CloseHandle(pi.hProcess);
                let _ = CloseHandle(pi.hThread);

                if !crashed {
                    let _ = fs::remove_file(&fuzz_path);
                }
            }
        }

        println!("Fuzzing complete.");
    }
}
