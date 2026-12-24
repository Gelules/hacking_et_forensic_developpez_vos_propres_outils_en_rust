// Port of Chapter 3 - Windows Debugger (mon_debugger.py through mon_debugger_final.py)
// Consolidated Windows debugger with process creation, attach/detach,
// thread enumeration, context reading, and breakpoints.
// Compiles on all platforms but only functional on Windows.

fn main() {
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("Windows uniquement : ce débogueur utilise l'API de débogage Win32.");
        std::process::exit(1);
    }

    #[cfg(target_os = "windows")]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let result = match args.as_slice() {
            ["create", command, breakpoints @ ..] => win::parse_breakpoints(breakpoints)
                .map(|breakpoints| win::create_and_debug(command, breakpoints)),
            ["attach", pid, breakpoints @ ..] => win::parse_breakpoints(breakpoints)
                .zip(pid.parse().ok())
                .map(|(breakpoints, pid)| win::attach_and_debug(pid, breakpoints)),
            _ => None,
        };
        if let Err(e) = result.unwrap_or_else(|| Err(win::USAGE.into())) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        if let Some(e) = win::LOST.get() {
            eprintln!("Session interrompue : {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "windows")]
mod win {
    use std::collections::{HashMap, HashSet};
    use std::ffi::{c_void, CString};
    use std::io::{stdout, Read, Write};
    use std::mem;
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
    use std::sync::OnceLock;
    use windows::core::{Owned, HSTRING, PCSTR, PWSTR};
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Console::*;
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::LibraryLoader::*;
    use windows::Win32::System::Memory::*;
    use windows::Win32::System::Threading::*;

    pub const USAGE: &str = "\
Usage: win_debugger <create <commande>|attach <pid>> [point d'arrêt]...
Points d'arrêt, chacun retiré dès qu'il est atteint :
  bp <adresse>                   logiciel (INT3)
  hw <adresse> 1 x               matériel, à l'exécution
  hw <adresse> <1|2|4> <w|rw>    matériel, à l'écriture ou à tout accès
  mem <adresse> <taille>         mémoire, un arrêt pour chaque page de 4 Kio de la zone
<adresse> : <dll>!<fonction>, comme msvcrt.dll!printf, ou 0x<hexadécimal>";

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

    /// Une sortie fermée (`| more` quitté) fait partir le débogueur au prochain événement : une panique
    /// laisserait les points d'arrêt posés.
    macro_rules! println {
        ($($arg:tt)*) => {
            if let Err(e) = writeln!(stdout(), $($arg)*) {
                DETACH.store(true, Ordering::Relaxed);
                // Tuyau fermé : 109 ou 232 sous Windows, 233 sous wine
                if !matches!(e.raw_os_error(), Some(109 | 232 | 233)) {
                    let _ = LOST.set(e);
                }
            }
        };
    }

    /// Erreur d'écriture, disque plein par exemple : la suite de la session est perdue.
    pub static LOST: OnceLock<std::io::Error> = OnceLock::new();

    /// Retirer les points d'arrêt et partir, une fois l'événement en cours traité.
    static DETACH: AtomicBool = AtomicBool::new(false);

    /// Le processus attaché, jusqu'à la première demande de détachement.
    static ATTACHED: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

    /// Entrée ou Ctrl+C : détache le processus, qu'un point d'arrêt oublié ferait planter.
    /// Un second Ctrl+C interrompt le débogueur.
    unsafe extern "system" fn detach(event: u32) -> BOOL {
        DETACH.store(true, Ordering::Relaxed);
        let process = HANDLE(ATTACHED.swap(null_mut(), Ordering::Relaxed));
        if process.is_invalid() {
            return FALSE;
        }
        if let Err(e) = DebugBreakProcess(process) {
            println!("Détachement au prochain événement : {e}");
        }
        if event == CTRL_CLOSE_EVENT {
            // Au retour de cette fonction, Windows tuerait le débogueur avant qu'il ait fini
            Sleep(INFINITE);
        }
        TRUE
    }

    const PAGE: usize = 4096;
    const INT3: u8 = 0xCC;

    pub enum Address<'a> {
        Function(&'a str, &'a str),
        Raw(usize),
    }

    pub enum Kind {
        Software,
        Hardware { length: u64, condition: u64 },
        Memory(usize),
    }

    /// Rend None si la syntaxe de USAGE n'est pas respectée.
    pub fn parse_breakpoints<'a>(mut args: &[&'a str]) -> Option<Vec<(Address<'a>, Kind)>> {
        let mut breakpoints = Vec::new();
        while let [kind, address, rest @ ..] = args {
            let address = match address.rsplit_once('!') {
                Some((dll, function)) => Address::Function(dll, function),
                None => Address::Raw(usize::from_str_radix(address.strip_prefix("0x")?, 16).ok()?),
            };
            let (kind, rest) = match (*kind, rest) {
                ("bp", rest) => (Kind::Software, rest),
                ("hw", [length, condition, rest @ ..]) => {
                    // Conditions de DR7
                    let condition = match (*length, *condition) {
                        ("1", "x") => 0,
                        ("1" | "2" | "4", "w") => 1,
                        ("1" | "2" | "4", "rw") => 3,
                        _ => return None,
                    };
                    let length = length.parse().ok()?;
                    (Kind::Hardware { length, condition }, rest)
                }
                ("mem", [size, rest @ ..]) => {
                    let size = size.parse().ok().filter(|&size| size > 0)?;
                    (Kind::Memory(size), rest)
                }
                _ => return None,
            };
            breakpoints.push((address, kind));
            args = rest;
        }
        args.is_empty().then_some(breakpoints)
    }

    /// winnt.h aligne CONTEXT sur 16 octets, windows 0.58 seulement sur 8.
    #[repr(align(16))]
    struct Context(CONTEXT);

    pub fn create_and_debug(command: &str, requested: Vec<(Address, Kind)>) -> Result<()> {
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

            print_threads(pi.dwProcessId, enumerate_threads(pi.dwProcessId)?);
            Debugger::new(pi.dwProcessId, pi.hProcess, requested).debug_loop(true)?;
        }
        Ok(())
    }

    pub fn attach_and_debug(pid: u32, requested: Vec<(Address, Kind)>) -> Result<()> {
        unsafe {
            let process = OpenProcess(PROCESS_ALL_ACCESS, false, pid)
                .and_then(|process| {
                    ATTACHED.store(process.0, Ordering::Relaxed);
                    // Dès maintenant : avant DebugSetProcessKillOnExit, un débogueur interrompu tue la cible
                    SetConsoleCtrlHandler(Some(detach), true)?;
                    DebugActiveProcess(pid)?;
                    DebugSetProcessKillOnExit(false)?;
                    Ok(process)
                })
                .map_err(|e| format!("Failed to attach to PID {pid}: {e}"))?;
            println!("Attached to PID {pid}");
            let mut debugger = Debugger::new(pid, process, requested);
            match debugger.debug_loop(false) {
                Ok(true) => {
                    DebugActiveProcessStop(pid)?;
                    println!("Detached from PID {pid}");
                }
                Ok(false) => {}
                // La fin du débogueur détachera la cible
                Err(e) => {
                    if let Err(e) = debugger.clear() {
                        eprintln!("Des points d'arrêt restent dans la cible : {e}");
                    }
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    unsafe fn print_threads(pid: u32, threads: impl IntoIterator<Item = u32>) {
        for tid in threads {
            println!("  Thread ID: {tid} (owner PID: {pid})");
            match get_thread_context(tid, CONTEXT_FULL_AMD64) {
                Ok((_, Context(context))) => {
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
        }
    }

    unsafe fn enumerate_threads(pid: u32) -> Result<Vec<u32>> {
        let snapshot = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?);
        let mut threads = Vec::new();
        let mut te: THREADENTRY32 = mem::zeroed();
        te.dwSize = mem::size_of::<THREADENTRY32>() as u32;
        let mut found = Thread32First(*snapshot, &mut te);
        while found.is_ok() {
            if te.th32OwnerProcessID == pid {
                threads.push(te.th32ThreadID);
            }
            found = Thread32Next(*snapshot, &mut te);
        }
        Ok(threads)
    }

    unsafe fn get_thread_context(
        tid: u32,
        flags: CONTEXT_FLAGS,
    ) -> Result<(Owned<HANDLE>, Context)> {
        let thread = Owned::new(OpenThread(THREAD_ALL_ACCESS, false, tid)?);
        let mut context = Context(CONTEXT::default());
        context.0.ContextFlags = flags;
        GetThreadContext(*thread, &mut context.0)?;
        Ok((thread, context))
    }

    /// mon_debugger_final.py (p. 148 à 154)
    #[derive(Default)]
    struct Debugger<'a> {
        pid: u32,
        process: HANDLE,
        /// Points d'arrêt à poser quand les DLL de la cible seront chargées.
        requested: Vec<(Address<'a>, Kind)>,
        /// Entrée du programme créé, avant laquelle Windows remet à zéro les registres de débogage.
        entry: Option<usize>,
        /// Octets remplacés par INT3 ; gardés ensuite, car un autre thread a pu atteindre le même INT3.
        breakpoints: HashMap<usize, u8>,
        /// Adresse et bits de DR7 pour DR0 à DR3, à zéro une fois le point d'arrêt retiré.
        hardware_breakpoints: Vec<(u64, u64)>,
        guarded_pages: HashSet<usize>,
        /// Threads déjà annoncés par un événement : lire les registres d'un autre peut bloquer wine.
        threads: HashSet<u32>,
    }

    impl<'a> Debugger<'a> {
        fn new(pid: u32, process: HANDLE, requested: Vec<(Address<'a>, Kind)>) -> Self {
            Self {
                pid,
                process,
                requested,
                ..Default::default()
            }
        }

        /// Suit la cible et ses processus fils jusqu'à la fin du dernier, ou jusqu'à DETACH ;
        /// rend true si la cible vit encore.
        unsafe fn debug_loop(&mut self, created: bool) -> Result<bool> {
            let mut event: DEBUG_EVENT = mem::zeroed();
            let mut processes = 0;
            // Un thread bloqué dans une DllMain retient l'INT3 de l'attachement : ne l'attendre qu'une
            // seconde sans événement
            let mut timeout = if created { INFINITE } else { 1000 };
            println!("Entering debug loop for PID {}...", self.pid);

            loop {
                let late = match WaitForDebugEvent(&mut event, timeout) {
                    // Détachement : plus aucun point d'arrêt posé ni aucun événement en attente
                    Err(_) if timeout == 0 => return Ok(true),
                    Err(_) if timeout == 1000 => {
                        // L'annonce d'un nouveau thread, elle, arrête la cible
                        let _ = DebugBreakProcess(self.process);
                        WaitForDebugEvent(&mut event, INFINITE)?;
                        true
                    }
                    result => result.map(|()| false)?,
                };
                println!(
                    "Code d'événement : {} Thread ID : {}",
                    event.dwDebugEventCode.0, event.dwThreadId
                );
                let ours = event.dwProcessId == self.pid;
                if ours {
                    self.threads.insert(event.dwThreadId);
                }
                let mut status = DBG_CONTINUE;

                match event.dwDebugEventCode {
                    EXCEPTION_DEBUG_EVENT => {
                        let record = &event.u.Exception.ExceptionRecord;
                        if !self.exception(ours, event.dwThreadId, record)? {
                            // Rendue à la cible, qui la traite ou se termine : acquittée, elle se répéterait sans fin
                            status = DBG_EXCEPTION_NOT_HANDLED;
                        }
                    }
                    CREATE_THREAD_DEBUG_EVENT => {
                        println!("Thread created");
                        // Pas encore démarré : lire ses registres bloquerait wine, qui l'annoncera de nouveau
                        if event.u.CreateThread.lpThreadLocalBase.is_null() {
                            self.threads.remove(&event.dwThreadId);
                        }
                        if ours && !self.hardware_breakpoints.is_empty() {
                            self.write_debug_registers(event.dwThreadId)?;
                        }
                    }
                    EXIT_THREAD_DEBUG_EVENT => {
                        println!("Thread exited");
                        self.threads.remove(&event.dwThreadId);
                    }
                    CREATE_PROCESS_DEBUG_EVENT => {
                        println!("Process created");
                        processes += 1;
                        let info = &event.u.CreateProcessInfo;
                        let _ = CloseHandle(info.hFile);
                        if created && ours && !self.requested.is_empty() {
                            let entry = info.lpStartAddress.map_or(0, |start| start as usize);
                            self.bp_set(entry)?;
                            self.entry = Some(entry);
                        }
                    }
                    EXIT_PROCESS_DEBUG_EVENT => {
                        println!("Process exited");
                        processes -= 1;
                    }
                    LOAD_DLL_DEBUG_EVENT => {
                        let _ = CloseHandle(event.u.LoadDll.hFile);
                    }
                    OUTPUT_DEBUG_STRING_EVENT => println!("Debug string output"),
                    _ => {}
                }

                // Premier arrêt d'une cible attachée, une fois tous ses threads annoncés
                let exception = event.dwDebugEventCode == EXCEPTION_DEBUG_EVENT;
                if timeout == 1000 && (exception || late && processes != 0) {
                    timeout = INFINITE;
                    self.present();
                    self.set_requested()?;
                }
                if DETACH.load(Ordering::Relaxed) && timeout != 0 {
                    // L'INT3 du point d'entrée, qui pose les points demandés, peut encore arriver
                    self.requested.clear();
                    self.clear()?;
                    timeout = 0;
                }
                ContinueDebugEvent(event.dwProcessId, event.dwThreadId, status)?;
                if processes == 0 {
                    if !self.requested.is_empty() {
                        return Err("Cible terminée avant la pose des points d'arrêt".into());
                    }
                    return Ok(false);
                }
            }
        }

        /// Affiche les registres des threads annoncés, puis attend la touche Entrée.
        unsafe fn present(&self) {
            print_threads(self.pid, self.threads.iter().copied());
            println!("Entrée ou Ctrl+C pour se détacher");
            std::thread::spawn(|| {
                if std::io::stdin().read(&mut [0]).is_ok_and(|n| n > 0) {
                    let _ = detach(CTRL_C_EVENT);
                }
            });
        }

        /// Rend false si l'exception n'est pas due au débogueur.
        unsafe fn exception(
            &mut self,
            ours: bool,
            tid: u32,
            record: &EXCEPTION_RECORD,
        ) -> Result<bool> {
            let code = record.ExceptionCode;
            let addr = record.ExceptionAddress as usize;
            println!("Exception: code=0x{:08x} addr=0x{addr:016x}", code.0);
            match code {
                EXCEPTION_BREAKPOINT | STATUS_WX86_BREAKPOINT => {
                    self.exception_handler_breakpoint(tid, addr)?;
                    return Ok(true);
                }
                EXCEPTION_SINGLE_STEP if ours => return self.exception_handler_single_step(tid),
                EXCEPTION_GUARD_PAGE if ours => {
                    let accessed = record.ExceptionInformation[1];
                    println!("  -> Page de garde : accès à 0x{accessed:016x}");
                    return Ok(self.guarded_pages.remove(&(accessed & !(PAGE - 1))));
                }
                EXCEPTION_ACCESS_VIOLATION => println!("  -> Access violation"),
                _ => {}
            }
            Ok(false)
        }

        unsafe fn exception_handler_breakpoint(&mut self, tid: u32, addr: usize) -> Result<()> {
            let Some(&original) = self.breakpoints.get(&addr) else {
                println!("  -> Breakpoint hit");
                return Ok(());
            };
            self.write_process_memory(addr, &[original])?;
            let (thread, mut context) = get_thread_context(tid, CONTEXT_FULL_AMD64)?;
            context.0.Rip = addr as u64;
            SetThreadContext(*thread, &context.0)?;
            if self.entry == Some(addr) {
                println!("  -> Point d'entrée du programme");
                self.entry = None;
                return self.set_requested();
            }
            println!("  -> Point d'arrêt logiciel atteint");
            Ok(())
        }

        unsafe fn exception_handler_single_step(&mut self, tid: u32) -> Result<bool> {
            let (thread, mut context) = get_thread_context(tid, CONTEXT_DEBUG_REGISTERS_AMD64)?;
            let mut hit = false;
            for (slot, breakpoint) in self.hardware_breakpoints.iter_mut().enumerate() {
                if context.0.Dr6 & (1 << slot) != 0 {
                    println!("  -> Point d'arrêt matériel DR{slot} atteint");
                    *breakpoint = (0, 0);
                    hit = true;
                }
            }
            if hit {
                context.0.Dr6 = 0;
                SetThreadContext(*thread, &context.0)?;
                self.update_threads();
            } else {
                println!("  -> Single step");
            }
            Ok(hit)
        }

        unsafe fn set_requested(&mut self) -> Result<()> {
            // Une cible 32 bits a d'autres DLL et d'autres registres que le débogueur
            let mut wow64 = BOOL::default();
            IsWow64Process(self.process, &mut wow64)?;
            if wow64.as_bool() && !self.requested.is_empty() {
                return Err("Les points d'arrêt demandent une cible 64 bits".into());
            }
            for (address, kind) in mem::take(&mut self.requested) {
                let addr = match address {
                    Address::Raw(addr) => addr,
                    Address::Function(dll, function) => self
                        .func_resolve(dll, function)
                        .map_err(|e| format!("{dll}!{function} : {e}"))?,
                };
                match kind {
                    Kind::Software => self.bp_set(addr),
                    Kind::Hardware { length, condition } => self.bp_set_hw(addr, length, condition),
                    Kind::Memory(size) => self.bp_set_mem(addr, size),
                }
                .map_err(|e| format!("Point d'arrêt impossible en {addr:#x} : {e}"))?;
                println!("Point d'arrêt posé en 0x{addr:016x}");
            }
            Ok(())
        }

        /// Une DLL a la même adresse dans tous les processus où elle est chargée, ce que son en-tête confirme.
        unsafe fn func_resolve(&self, dll: &str, function: &str) -> Result<usize> {
            // Charge la DLL sans exécuter son code dans le débogueur
            let module = LoadLibraryExW(&HSTRING::from(dll), None, DONT_RESOLVE_DLL_REFERENCES)?;
            let function = CString::new(function)?;
            let addr = GetProcAddress(module, PCSTR(function.as_ptr().cast()))
                .ok_or_else(windows::core::Error::from_win32)? as usize;

            // Une DLL peut renvoyer une fonction vers une autre
            let mut info = MEMORY_BASIC_INFORMATION::default();
            VirtualQuery(Some(addr as _), &mut info, mem::size_of_val(&info));
            let base = info.AllocationBase;
            let header = std::slice::from_raw_parts(base as *const u8, PAGE);
            match self.read_process_memory(base as usize, PAGE) {
                Ok(copy) if copy == header => Ok(addr),
                _ => Err("DLL absente de la cible, ou chargée à une autre adresse".into()),
            }
        }

        unsafe fn read_process_memory(&self, addr: usize, length: usize) -> Result<Vec<u8>> {
            let mut data = vec![0; length];
            let buffer = data.as_mut_ptr().cast();
            ReadProcessMemory(self.process, addr as _, buffer, length, None)?;
            Ok(data)
        }

        unsafe fn write_process_memory(&self, addr: usize, data: &[u8]) -> Result<()> {
            let buffer = data.as_ptr().cast();
            WriteProcessMemory(self.process, addr as _, buffer, data.len(), None)?;
            Ok(())
        }

        unsafe fn bp_set(&mut self, addr: usize) -> Result<()> {
            let original = self.read_process_memory(addr, 1)?[0];
            if original != INT3 {
                self.write_process_memory(addr, &[INT3])?;
                self.breakpoints.insert(addr, original);
            }
            Ok(())
        }

        unsafe fn bp_set_hw(&mut self, addr: usize, length: u64, condition: u64) -> Result<()> {
            let slot = self.hardware_breakpoints.len();
            if slot == 4 {
                return Err("il n'y a que quatre registres d'adresse, DR0 à DR3".into());
            }
            let addr = addr as u64;
            if !addr.is_multiple_of(length) {
                return Err(format!("adresse non alignée sur {length} octets").into());
            }
            let dr7 = 1 << (slot * 2) | (condition | (length - 1) << 2) << (slot * 4 + 16);
            self.hardware_breakpoints.push((addr, dr7));
            self.update_threads();
            Ok(())
        }

        /// Recopie les points d'arrêt matériels dans les registres de débogage d'un thread.
        unsafe fn write_debug_registers(&self, tid: u32) -> Result<()> {
            let (thread, mut context) = get_thread_context(tid, CONTEXT_DEBUG_REGISTERS_AMD64)?;
            let c = &mut context.0;
            c.Dr7 = 0;
            for (register, (addr, dr7)) in [&mut c.Dr0, &mut c.Dr1, &mut c.Dr2, &mut c.Dr3]
                .into_iter()
                .zip(&self.hardware_breakpoints)
            {
                *register = *addr;
                c.Dr7 |= dr7;
            }
            SetThreadContext(*thread, c)?;
            Ok(())
        }

        unsafe fn update_threads(&self) {
            for &tid in &self.threads {
                // Un thread en train de se terminer n'a plus de registres à modifier
                if let Err(e) = self.write_debug_registers(tid) {
                    println!("Thread {tid} : registres de débogage inchangés : {e}");
                }
            }
        }

        unsafe fn bp_set_mem(&mut self, addr: usize, size: usize) -> Result<()> {
            for page in (addr & !(PAGE - 1)..addr.saturating_add(size)).step_by(PAGE) {
                // Une page que la cible garde déjà reste la sienne
                if self.guard(page, true)? {
                    self.guarded_pages.insert(page);
                }
            }
            Ok(())
        }

        /// Ajoute ou retire PAGE_GUARD à la protection d'une page ; rend false si c'était déjà fait.
        unsafe fn guard(&self, page: usize, on: bool) -> Result<bool> {
            let mut info = MEMORY_BASIC_INFORMATION::default();
            let length = mem::size_of_val(&info);
            VirtualQueryEx(self.process, Some(page as _), &mut info, length);
            let change = info.Protect.contains(PAGE_GUARD) != on;
            if change {
                let protection = PAGE_PROTECTION_FLAGS(info.Protect.0 ^ PAGE_GUARD.0);
                VirtualProtectEx(self.process, page as _, PAGE, protection, &mut info.Protect)?;
            }
            Ok(change)
        }

        /// Retire les points d'arrêt encore posés.
        unsafe fn clear(&mut self) -> Result<()> {
            // Sans vider la liste : des threads ont pu atteindre ces pages, et leurs exceptions attendent encore
            for &page in &self.guarded_pages {
                self.guard(page, false)?;
            }
            for (&addr, &original) in &self.breakpoints {
                let current = self.read_process_memory(addr, 1);
                if current.is_ok_and(|byte| byte == [INT3]) {
                    self.write_process_memory(addr, &[original])?;
                }
            }
            if !self.hardware_breakpoints.is_empty() {
                self.hardware_breakpoints.fill((0, 0));
                self.update_threads();
            }
            Ok(())
        }
    }
}
