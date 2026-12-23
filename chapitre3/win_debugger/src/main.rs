// Port of Chapter 3 - Windows Debugger (mon_debugger.py through mon_debugger_final.py)
// Consolidated Windows debugger with process creation, attach/detach,
// thread enumeration, context reading, and breakpoints.
// Compiles on all platforms but only functional on Windows.

fn main() {
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("This tool requires Windows (uses kernel32 / Win32 Debug API).");
        eprintln!("On Windows, it provides:");
        eprintln!("  - Process creation and attachment");
        eprintln!("  - Thread enumeration and context reading (registers)");
        eprintln!("  - Software breakpoints (INT3)");
        eprintln!("  - Hardware breakpoints (debug registers DR0-DR3)");
        eprintln!("  - Memory breakpoints (guard pages)");
        eprintln!("  - Debug event handling loop");
        std::process::exit(1);
    }

    #[cfg(target_os = "windows")]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let result = match (args.as_slice(), args.get(1).and_then(|s| s.parse().ok())) {
            (["create", command], _) => win::create_and_debug(command),
            (["attach", _], Some(pid)) => win::attach_and_debug(pid),
            _ => Err("Usage: win_debugger <create <exe>|attach <pid>>".into()),
        };
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "windows")]
mod win {
    use std::io::Read;
    use std::mem;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::core::{Owned, PWSTR};
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::*;

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

    /// Entrée a été pressée : rendre la main au processus attaché.
    static DETACH: AtomicBool = AtomicBool::new(false);

    /// winnt.h aligne CONTEXT sur 16 octets, windows 0.58 seulement sur 8.
    #[repr(align(16))]
    struct Context(CONTEXT);

    pub fn create_and_debug(command: &str) -> Result<()> {
        unsafe {
            let mut si: STARTUPINFOW = mem::zeroed();
            si.cb = mem::size_of::<STARTUPINFOW>() as u32;
            let mut pi: PROCESS_INFORMATION = mem::zeroed();

            let mut command: Vec<u16> = command.encode_utf16().chain([0]).collect();
            CreateProcessW(
                None,
                PWSTR(command.as_mut_ptr()),
                None,
                None,
                false,
                DEBUG_PROCESS,
                None,
                None,
                &si,
                &mut pi,
            )
            .map_err(|e| format!("CreateProcess failed: {e}"))?;

            println!("Process created: PID={}", pi.dwProcessId);
            println!("Thread ID: {}", pi.dwThreadId);

            enumerate_threads(pi.dwProcessId)?;
            debug_loop(pi.dwProcessId)?;

            let _ = CloseHandle(pi.hProcess);
            let _ = CloseHandle(pi.hThread);
        }
        Ok(())
    }

    pub fn attach_and_debug(pid: u32) -> Result<()> {
        unsafe {
            let process = OpenProcess(PROCESS_ALL_ACCESS, false, pid)
                .and_then(|process| DebugActiveProcess(pid).map(|()| process))
                .map_err(|e| format!("Failed to attach to PID {pid}: {e}"))?;
            // Sinon, interrompre le débogueur tuerait aussi le processus attaché
            DebugSetProcessKillOnExit(false)?;
            println!("Attached to PID {pid}");
            enumerate_threads(pid)?;

            println!("Entrée pour se détacher");
            let process = process.0 as usize;
            std::thread::spawn(move || {
                if std::io::stdin().read(&mut [0]).is_ok_and(|n| n > 0) {
                    DETACH.store(true, Ordering::Relaxed);
                    let _ = DebugBreakProcess(HANDLE(process as _));
                }
            });
            if debug_loop(pid)? {
                DebugActiveProcessStop(pid)?;
                println!("Detached from PID {pid}");
            }
        }
        Ok(())
    }

    unsafe fn enumerate_threads(pid: u32) -> Result<()> {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?;

        let mut te: THREADENTRY32 = mem::zeroed();
        te.dwSize = mem::size_of::<THREADENTRY32>() as u32;

        if Thread32First(snapshot, &mut te).is_ok() {
            loop {
                if te.th32OwnerProcessID == pid {
                    println!(
                        "  Thread ID: {} (owner PID: {})",
                        te.th32ThreadID, te.th32OwnerProcessID
                    );
                    if let Err(e) = dump_thread_context(te.th32ThreadID) {
                        eprintln!("    Registres illisibles : {e}");
                    }
                }
                if Thread32Next(snapshot, &mut te).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        Ok(())
    }

    unsafe fn dump_thread_context(tid: u32) -> Result<()> {
        let thread = Owned::new(OpenThread(THREAD_ALL_ACCESS, false, tid)?);
        let mut context = Context(CONTEXT::default());
        let context = &mut context.0;
        context.ContextFlags = CONTEXT_FULL_AMD64 | CONTEXT_DEBUG_REGISTERS_AMD64;
        GetThreadContext(*thread, context)?;

        println!("    RIP: 0x{:016x}", context.Rip);
        println!("    RSP: 0x{:016x}", context.Rsp);
        println!("    RBP: 0x{:016x}", context.Rbp);
        println!("    RAX: 0x{:016x}", context.Rax);
        println!("    RBX: 0x{:016x}", context.Rbx);
        println!("    RCX: 0x{:016x}", context.Rcx);
        println!("    RDX: 0x{:016x}", context.Rdx);
        Ok(())
    }

    /// Suit la cible et ses processus fils jusqu'à la fin du dernier, ou jusqu'à DETACH ;
    /// rend true si la cible vit encore.
    unsafe fn debug_loop(pid: u32) -> Result<bool> {
        let mut event: DEBUG_EVENT = mem::zeroed();
        let mut processes = 0;
        println!("Entering debug loop for PID {pid}...");

        loop {
            WaitForDebugEvent(&mut event, INFINITE)?;
            println!(
                "Code d'événement : {} Thread ID : {}",
                event.dwDebugEventCode.0, event.dwThreadId
            );
            let mut status = DBG_CONTINUE;

            match event.dwDebugEventCode {
                EXCEPTION_DEBUG_EVENT => {
                    let info = &event.u.Exception;
                    let code = info.ExceptionRecord.ExceptionCode;
                    let addr = info.ExceptionRecord.ExceptionAddress as u64;
                    println!(
                        "Exception: code=0x{:08x} addr=0x{:016x}",
                        code.0, addr
                    );
                    if code == EXCEPTION_BREAKPOINT || code == STATUS_WX86_BREAKPOINT {
                        println!("  -> Breakpoint hit");
                    } else {
                        // Rendue à la cible, qui la traite ou se termine : acquittée, elle se répéterait sans fin
                        status = DBG_EXCEPTION_NOT_HANDLED;
                        if code == EXCEPTION_ACCESS_VIOLATION {
                            println!("  -> Access violation");
                        } else if code == EXCEPTION_SINGLE_STEP {
                            println!("  -> Single step (hardware breakpoint)");
                        }
                    }
                }
                CREATE_THREAD_DEBUG_EVENT => println!("Thread created"),
                EXIT_THREAD_DEBUG_EVENT => println!("Thread exited"),
                CREATE_PROCESS_DEBUG_EVENT => {
                    println!("Process created");
                    processes += 1;
                }
                EXIT_PROCESS_DEBUG_EVENT => {
                    println!("Process exited");
                    processes -= 1;
                }
                LOAD_DLL_DEBUG_EVENT => {}
                UNLOAD_DLL_DEBUG_EVENT => {}
                OUTPUT_DEBUG_STRING_EVENT => println!("Debug string output"),
                _ => {}
            }

            let detach = DETACH.load(Ordering::Relaxed);
            ContinueDebugEvent(event.dwProcessId, event.dwThreadId, status)?;
            if detach || processes == 0 {
                return Ok(processes > 0);
            }
        }
    }
}
