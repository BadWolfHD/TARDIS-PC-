//! Le poche chiamate dirette a Windows di cui il nucleo ha bisogno. Tutto il codice `unsafe` del progetto sta qui.
//!
//! * cartelle di sistema lette dalle API e non dalle variabili d'ambiente: quelle le può cambiare anche un programma senza
//!   privilegi (`HKCU\Environment`), e un Cobalto avviato come amministratore le erediterebbe;
//! * creazione di una cartella che solo gli amministratori possono modificare (vedi `secure`);
//! * chiusura di un programma insieme a tutti quelli che ha avviato (vedi `ps::exec`);
//! * ora locale, istanza unica e nome dell'app nelle notifiche;
//! * un messaggio a schermo quando l'app non riesce nemmeno ad aprirsi.

#[cfg(windows)]
mod imp {
    use super::Signal;
    use std::ffi::OsString;
    use std::io;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::{Path, PathBuf};
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, LocalFree, ERROR_ALREADY_EXISTS, S_OK, WAIT_OBJECT_0};
    use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
    use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject};
    use windows_sys::Win32::System::Registry::{RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    use windows_sys::Win32::System::SystemInformation::{GetSystemDirectoryW, GetSystemWindowsDirectoryW};
    use windows_sys::Win32::System::Threading::{CreateEventW, OpenEventW, SetEvent, WaitForMultipleObjects, EVENT_MODIFY_STATE, INFINITE};
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_ID_INVALID, TIME_ZONE_INFORMATION};
    use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramData, FOLDERID_ProgramFiles, SHGetKnownFolderPath};
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, MessageBoxW, ASFW_ANY, MB_ICONERROR, MB_OK};

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn dir_from(f: unsafe extern "system" fn(*mut u16, u32) -> u32) -> Option<PathBuf> {
        let mut buf = [0u16; 1024];
        // SAFETY: il puntatore e la lunghezza descrivono `buf`, vivo per tutta la chiamata.
        let n = unsafe { f(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        (n > 0 && n < buf.len()).then(|| PathBuf::from(OsString::from_wide(&buf[..n])))
    }

    pub fn system32() -> Option<PathBuf> {
        dir_from(GetSystemDirectoryW)
    }

    pub fn windir() -> Option<PathBuf> {
        dir_from(GetSystemWindowsDirectoryW)
    }

    fn known_folder(id: &GUID) -> Option<PathBuf> {
        let mut p: *mut u16 = std::ptr::null_mut();
        // SAFETY: `id` e `p` sono validi; in caso di successo `p` è una stringa terminata da zero, da liberare comunque.
        unsafe {
            let hr = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p);
            let out = if hr == S_OK && !p.is_null() {
                let mut n = 0usize;
                while *p.add(n) != 0 {
                    n += 1;
                }
                Some(PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(p, n))))
            } else {
                None
            };
            CoTaskMemFree(p as *const _);
            out
        }
    }

    pub fn program_data() -> Option<PathBuf> {
        known_folder(&FOLDERID_ProgramData)
    }

    pub fn program_files() -> Option<PathBuf> {
        known_folder(&FOLDERID_ProgramFiles)
    }

    /// Crea la cartella con proprietario «Administrators» e accesso SOLO a SYSTEM e agli amministratori, senza ereditare nulla.
    /// I permessi ci sono dal primo istante. Se la cartella esiste già fallisce: potrebbe averla preparata qualcun altro.
    pub fn create_admin_only_dir(path: &Path) -> io::Result<()> {
        let sddl = wide(std::ffi::OsStr::new("O:BAG:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"));
        let p = wide(path.as_os_str());
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: stringhe terminate da zero e vive per tutta la chiamata; `sd` è allocato da Windows e liberato qui sotto.
        unsafe {
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, std::ptr::null_mut()) == 0 {
                return Err(io::Error::last_os_error());
            }
            let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
            let ok = CreateDirectoryW(p.as_ptr(), &sa);
            let err = io::Error::last_os_error();
            LocalFree(sd as _);
            if ok == 0 {
                return Err(err);
            }
        }
        Ok(())
    }

    /// Un gruppo di processi di Windows («job»): contiene il programma avviato e tutti quelli che avvia a sua volta.
    /// Chiudere l'oggetto NON termina nessuno: succede solo con `kill`.
    pub struct ProcessTree(OwnedHandle);

    impl ProcessTree {
        pub fn attach(child: &std::process::Child) -> Option<ProcessTree> {
            // SAFETY: il handle del figlio è valido finché vive `child`; quello del job passa a `OwnedHandle`, che lo chiude.
            unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if job.is_null() {
                    return None;
                }
                let job = OwnedHandle::from_raw_handle(job as _);
                (AssignProcessToJobObject(job.as_raw_handle() as _, child.as_raw_handle() as _) != 0).then_some(ProcessTree(job))
            }
        }

        pub fn kill(&self) {
            // SAFETY: il handle del job è valido finché vive `self`.
            unsafe { TerminateJobObject(self.0.as_raw_handle() as _, 1) };
        }
    }

    /// Minuti da aggiungere all'ora UTC per avere quella locale, adesso.
    pub fn local_offset_min() -> i64 {
        // SAFETY: struttura di soli numeri, riempita dalla chiamata.
        let mut tz: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: `tz` è valida e scrivibile.
        let extra = match unsafe { GetTimeZoneInformation(&mut tz) } {
            TIME_ZONE_ID_INVALID => return 0,
            2 => tz.DaylightBias, // TIME_ZONE_ID_DAYLIGHT
            1 => tz.StandardBias, // TIME_ZONE_ID_STANDARD
            _ => 0,
        };
        -i64::from(tz.Bias + extra)
    }

    /// Una sola copia per volta dello stesso eseguibile. `false` = ce n'è già una con gli stessi diritti: le è stato chiesto
    /// di mostrarsi e questa deve uscire. La copia da amministratore invece prende il posto di quella normale.
    pub fn single_instance(elevated: bool, on: impl Fn(Signal) + Send + 'static) -> bool {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::env::current_exe().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default().hash(&mut h);
        let id = h.finish();
        let name = |what: &str, el: bool| wide(format!("Local\\Cobalto-{id:016x}-{}-{what}", if el { "admin" } else { "utente" }).as_ref());
        let mut events = vec![];
        for what in ["mostra", "chiudi"] {
            // SAFETY: nome terminato da zero, vivo per la chiamata; l'handle valido passa a `OwnedHandle`.
            let (h, exists) = unsafe {
                let h = CreateEventW(std::ptr::null(), 0, 0, name(what, elevated).as_ptr());
                (h, GetLastError() == ERROR_ALREADY_EXISTS)
            };
            if h.is_null() {
                return true; // senza evento si rinuncia al controllo, non all'app
            }
            // SAFETY: `h` è valido e di nostra proprietà.
            let h = unsafe { OwnedHandle::from_raw_handle(h) };
            if exists {
                // SAFETY: handle valido. La copia già aperta può venire in primo piano perché questa, appena avviata, glielo cede.
                unsafe {
                    AllowSetForegroundWindow(ASFW_ANY);
                    SetEvent(h.as_raw_handle());
                }
                return false;
            }
            events.push(h);
        }
        if elevated {
            // SAFETY: nome valido; l'handle, se c'è, si chiude subito dopo l'uso.
            unsafe {
                let h = OpenEventW(EVENT_MODIFY_STATE, 0, name("chiudi", false).as_ptr());
                if !h.is_null() {
                    SetEvent(h);
                    CloseHandle(h);
                }
            }
        }
        std::thread::spawn(move || {
            let raw = [events[0].as_raw_handle(), events[1].as_raw_handle()];
            loop {
                // SAFETY: due handle validi, tenuti vivi da `events`.
                match unsafe { WaitForMultipleObjects(2, raw.as_ptr(), 0, INFINITE) } {
                    WAIT_OBJECT_0 => on(Signal::Show),
                    n if n == WAIT_OBJECT_0 + 1 => on(Signal::Quit),
                    _ => return,
                }
            }
        });
        true
    }

    fn app_id_key(id: &str) -> Vec<u16> {
        wide(format!("Software\\Classes\\AppUserModelId\\{id}").as_ref())
    }

    /// Il nome da mostrare nelle notifiche. Windows lo cerca nel registro dell'utente, anche per un programma non installato.
    pub fn register_app_id(id: &str, name: &str) -> io::Result<()> {
        let v = wide(name.as_ref());
        // SAFETY: stringhe terminate da zero, vive per la chiamata; la lunghezza è in byte.
        let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, app_id_key(id).as_ptr(), wide("DisplayName".as_ref()).as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32) };
        if r == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(r as i32))
        }
    }

    pub fn unregister_app_id(id: &str) {
        // SAFETY: stringa terminata da zero. Cancella solo la chiave creata qui sopra.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, app_id_key(id).as_ptr()) };
    }

    pub fn fatal_message(title: &str, text: &str) {
        let (t, m) = (wide(std::ffi::OsStr::new(title)), wide(std::ffi::OsStr::new(text)));
        // SAFETY: stringhe terminate da zero e vive per tutta la chiamata.
        unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR) };
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Signal;
    use std::io;
    use std::path::{Path, PathBuf};

    pub fn system32() -> Option<PathBuf> {
        None
    }
    pub fn windir() -> Option<PathBuf> {
        None
    }
    pub fn program_data() -> Option<PathBuf> {
        None
    }
    pub fn program_files() -> Option<PathBuf> {
        None
    }
    pub fn create_admin_only_dir(_path: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// Fuori da Windows: il gruppo di processi POSIX, creato da `ps::exec` con lo stesso numero del figlio.
    pub struct ProcessTree(#[cfg(unix)] i32);

    impl ProcessTree {
        #[cfg(unix)]
        pub fn attach(child: &std::process::Child) -> Option<ProcessTree> {
            i32::try_from(child.id()).ok().filter(|p| *p > 1).map(ProcessTree)
        }
        #[cfg(not(unix))]
        pub fn attach(_child: &std::process::Child) -> Option<ProcessTree> {
            None
        }
        pub fn kill(&self) {
            #[cfg(unix)]
            // SAFETY: semplice chiamata di sistema; il numero è quello del gruppo creato da noi, mai 0 o 1.
            unsafe {
                libc::kill(-self.0, libc::SIGKILL);
            }
        }
    }

    pub fn local_offset_min() -> i64 {
        #[cfg(unix)]
        // SAFETY: `t` e `tm` sono locali e validi per tutta la chiamata.
        unsafe {
            let t = libc::time(std::ptr::null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            if !libc::localtime_r(&t, &mut tm).is_null() {
                return tm.tm_gmtoff as i64 / 60;
            }
        }
        0
    }

    pub fn single_instance(_elevated: bool, _on: impl Fn(Signal) + Send + 'static) -> bool {
        true
    }
    pub fn register_app_id(_id: &str, _name: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    pub fn unregister_app_id(_id: &str) {}

    pub fn fatal_message(title: &str, text: &str) {
        eprintln!("{title}: {text}");
    }
}

/// Cosa un'altra copia di Cobalto chiede a questa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signal {
    /// L'utente ha riaperto Cobalto: mostra la finestra che c'è già.
    Show,
    /// È partita la copia da amministratore: questa le lascia il posto.
    Quit,
}

pub use imp::*;
