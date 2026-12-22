//! Le poche chiamate dirette a Windows di cui il nucleo ha bisogno. Tutto il codice `unsafe` del progetto sta qui.
//!
//! * cartelle di sistema lette dalle API e non dalle variabili d'ambiente: quelle le può cambiare anche un programma senza
//!   privilegi (`HKCU\Environment`), e un Cobalto avviato come amministratore le erediterebbe;
//! * creazione di una cartella che solo gli amministratori possono modificare (vedi `secure`);
//! * chiusura di un programma insieme a tutti quelli che ha avviato (vedi `ps::exec`);
//! * un messaggio a schermo quando l'app non riesce nemmeno ad aprirsi.

#[cfg(windows)]
mod imp {
    use std::ffi::OsString;
    use std::io;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::{Path, PathBuf};
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{LocalFree, S_OK};
    use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
    use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject};
    use windows_sys::Win32::System::SystemInformation::{GetSystemDirectoryW, GetSystemWindowsDirectoryW};
    use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramData, FOLDERID_ProgramFiles, SHGetKnownFolderPath};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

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

    pub fn fatal_message(title: &str, text: &str) {
        let (t, m) = (wide(std::ffi::OsStr::new(title)), wide(std::ffi::OsStr::new(text)));
        // SAFETY: stringhe terminate da zero e vive per tutta la chiamata.
        unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR) };
    }
}

#[cfg(not(windows))]
mod imp {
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

    pub fn fatal_message(title: &str, text: &str) {
        eprintln!("{title}: {text}");
    }
}

pub use imp::*;
