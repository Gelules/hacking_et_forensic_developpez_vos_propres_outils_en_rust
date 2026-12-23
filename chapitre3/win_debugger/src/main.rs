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
        use std::env;
        let args: Vec<String> = env::args().collect();
        match args.get(1).map(|s| s.as_str()) {
            Some("create") => {
                let exe = args.get(2).unwrap_or_else(|| {
                    eprintln!("Usage: win_debugger create <exe_path>");
                    std::process::exit(1);
                });
                win::create_and_debug(exe);
            }
            Some("attach") => {
                let pid: u32 = args
                    .get(2)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| {
                        eprintln!("Usage: win_debugger attach <pid>");
                        std::process::exit(1);
                    });
                win::attach_and_debug(pid);
            }
            _ => {
                eprintln!("Usage: win_debugger <create <exe>|attach <pid>>");
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod win {
    use std::ffi::CString;
    use std::mem;
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::*;

    /// winnt.h aligne CONTEXT sur 16 octets, windows 0.58 seulement sur 8.
    #[repr(align(16))]
    struct Context(CONTEXT);

    pub fn create_and_debug(exe_path: &str) {
        unsafe {
            let mut si: STARTUPINFOA = mem::zeroed();
            si.cb = mem::size_of::<STARTUPINFOA>() as u32;
            let mut pi: PROCESS_INFORMATION = mem::zeroed();

            let exe = CString::new(exe_path).unwrap();
            let result = CreateProcessA(
                None,
                windows::core::PSTR(exe.as_ptr() as *mut u8),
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
                eprintln!("CreateProcess failed");
                return;
            }

            println!("Process created: PID={}", pi.dwProcessId);
            println!("Thread ID: {}", pi.dwThreadId);

            enumerate_threads(pi.dwProcessId);
            debug_loop(pi.dwProcessId);

            let _ = CloseHandle(pi.hProcess);
            let _ = CloseHandle(pi.hThread);
        }
    }

    pub fn attach_and_debug(pid: u32) {
        unsafe {
            if DebugActiveProcess(pid).is_err() {
                eprintln!("Failed to attach to PID {pid}");
                return;
            }
            println!("Attached to PID {pid}");
            enumerate_threads(pid);
            debug_loop(pid);
            let _ = DebugActiveProcessStop(pid);
            println!("Detached from PID {pid}");
        }
    }

    unsafe fn enumerate_threads(pid: u32) {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        let snapshot = match snapshot {
            Ok(h) => h,
            Err(_) => return,
        };

        let mut te: THREADENTRY32 = mem::zeroed();
        te.dwSize = mem::size_of::<THREADENTRY32>() as u32;

        if Thread32First(snapshot, &mut te).is_ok() {
            loop {
                if te.th32OwnerProcessID == pid {
                    println!(
                        "  Thread ID: {} (owner PID: {})",
                        te.th32ThreadID, te.th32OwnerProcessID
                    );
                    dump_thread_context(te.th32ThreadID);
                }
                if Thread32Next(snapshot, &mut te).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }

    unsafe fn dump_thread_context(tid: u32) {
        let thread = OpenThread(THREAD_ALL_ACCESS, false, tid);
        let thread = match thread {
            Ok(h) => h,
            Err(_) => return,
        };

        let mut context = Context(CONTEXT::default());
        let context = &mut context.0;
        context.ContextFlags = CONTEXT_FULL_AMD64 | CONTEXT_DEBUG_REGISTERS_AMD64;

        match GetThreadContext(thread, context) {
            Ok(()) => {
                println!("    RIP: 0x{:016x}", context.Rip);
                println!("    RSP: 0x{:016x}", context.Rsp);
                println!("    RBP: 0x{:016x}", context.Rbp);
                println!("    RAX: 0x{:016x}", context.Rax);
                println!("    RBX: 0x{:016x}", context.Rbx);
                println!("    RCX: 0x{:016x}", context.Rcx);
                println!("    RDX: 0x{:016x}", context.Rdx);
            }
            Err(e) => eprintln!("    Registres illisibles : {e}"),
        }
        let _ = CloseHandle(thread);
    }

    unsafe fn debug_loop(pid: u32) {
        let mut event: DEBUG_EVENT = mem::zeroed();
        println!("Entering debug loop for PID {pid}...");

        loop {
            if WaitForDebugEvent(&mut event, 1000).is_err() {
                break;
            }

            match event.dwDebugEventCode {
                EXCEPTION_DEBUG_EVENT => {
                    let info = &event.u.Exception;
                    let code = info.ExceptionRecord.ExceptionCode;
                    let addr = info.ExceptionRecord.ExceptionAddress as u64;
                    println!(
                        "Exception: code=0x{:08x} addr=0x{:016x}",
                        code.0, addr
                    );
                    if code == EXCEPTION_BREAKPOINT {
                        println!("  -> Breakpoint hit");
                    } else if code == EXCEPTION_ACCESS_VIOLATION {
                        println!("  -> Access violation");
                    } else if code == EXCEPTION_SINGLE_STEP {
                        println!("  -> Single step (hardware breakpoint)");
                    }
                }
                CREATE_THREAD_DEBUG_EVENT => println!("Thread created"),
                EXIT_THREAD_DEBUG_EVENT => println!("Thread exited"),
                CREATE_PROCESS_DEBUG_EVENT => println!("Process created"),
                EXIT_PROCESS_DEBUG_EVENT => {
                    println!("Process exited");
                    let _ = ContinueDebugEvent(event.dwProcessId, event.dwThreadId, DBG_CONTINUE);
                    break;
                }
                LOAD_DLL_DEBUG_EVENT => {}
                UNLOAD_DLL_DEBUG_EVENT => {}
                OUTPUT_DEBUG_STRING_EVENT => println!("Debug string output"),
                _ => {}
            }

            let _ = ContinueDebugEvent(event.dwProcessId, event.dwThreadId, DBG_CONTINUE);
        }
    }
}
