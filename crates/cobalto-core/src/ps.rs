//! Esecuzione di comandi di sistema e script PowerShell.
//!
//! Principi di trasparenza:
//! * gli script sono file di testo inclusi nel programma, scritti in `<dati>/scripts/` così
//!   l'utente può leggerli;
//! * ogni esecuzione viene registrata nel registro operazioni (tipo "comando");
//! * i parametri passano da una variabile d'ambiente (`COBALTO_PARAMS`), mai interpolati in
//!   stringhe di comando, quindi non esiste iniezione di comandi;
//! * nessuna finestra viene mostrata e nessun comando viene nascosto all'utente: la
//!   visualizzazione "Comandi eseguiti" nelle Impostazioni li elenca tutti.

use crate::oplog::OpLog;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const COMMON: &str = include_str!("scripts/_common.ps1");
/// Prima riga degli script da amministratore: PowerShell cerca i comandi solo tra i moduli di Windows e non, per primi,
/// tra quelli in `Documenti\WindowsPowerShell\Modules`, che qualunque programma dell'utente può scrivere.
const SYSTEM_MODULES_ONLY: &str = "$env:PSModulePath = \"$PSHOME\\Modules\"\n";
const MAX_OUTPUT: usize = 48 * 1024 * 1024;

#[derive(Clone, Copy)]
pub struct Script {
    pub name: &'static str,
    pub body: &'static str,
    /// Se `true` antepone le funzioni comuni (`Ms`, `RegVal`, `Emit`).
    pub common: bool,
    pub description: &'static str,
}

pub mod scripts {
    use super::Script;
    macro_rules! script {
        ($id:ident, $file:literal, $common:expr, $desc:literal) => {
            pub const $id: Script = Script { name: $file, body: include_str!(concat!("scripts/", $file, ".ps1")), common: $common, description: $desc };
        };
    }
    script!(INVENTORY, "inventory", true, "Inventario hardware e configurazione (sola lettura)");
    script!(PROBE, "probe", false, "Sonda contatori prestazioni GPU/CPU/zone termiche (sola lettura, persistente)");
    script!(STABILITY, "stability", true, "Eventi di stabilità del registro di sistema (sola lettura)");
    script!(DRIVERS, "drivers", true, "Driver installati e dispositivi con errori (sola lettura)");
    script!(WINUPDATE, "winupdate", true, "Ricerca aggiornamenti su Windows Update (nessun download)");
    script!(ACT_WINUPDATE, "act_winupdate", true, "Scarica e installa SOLO gli aggiornamenti di Windows Update scelti dall'utente (API ufficiale di Microsoft), senza riavviare");
    script!(STARTUP, "startup", true, "Programmi all'avvio (sola lettura)");
    script!(APPS, "apps", true, "Applicazioni installate (sola lettura)");
    script!(SERVICES, "services", true, "Servizi Windows (sola lettura)");
    script!(ACT_REGISTRY, "act_registry", true, "Lettura/scrittura di valori di registro predefiniti, con backup");
    script!(ACT_STARTUP, "act_startup", true, "Abilita/disabilita una voce di avvio (StartupApproved), reversibile");
    script!(ACT_SERVICE, "act_service", true, "Modifica il tipo di avvio di un servizio, con backup");
    script!(ACT_POWER, "act_power", true, "Cambia il piano di alimentazione attivo, con backup");
    script!(ACT_GROUP, "act_group", true, "Aggiunge/rimuove l'utente dal gruppo Performance Log Users");
    script!(FILEVER, "filever", true, "Versione di file eseguibili (sola lettura)");
    script!(
        ACT_CLEAN,
        "act_clean",
        true,
        "Pulizie di sistema che richiedono comandi di Windows: Cestino, cache di Ottimizzazione recapito, archivio componenti (la misura del Cestino è di sola lettura)"
    );
    script!(ACT_RESTOREPOINT, "act_restorepoint", true, "Punto di ripristino di Windows: lettura dell'ultimo e creazione di uno nuovo");
    script!(CRASHES, "crashes", true, "Dettaglio degli arresti anomali dal registro eventi (sola lettura)");
    script!(DISPLAYS, "displays", true, "Schermi collegati e frequenze di aggiornamento supportate (sola lettura)");
    script!(ACT_NVIDIAAPP, "act_nvidiaapp", true, "App NVIDIA: la cerca tra le app del menu Start (sola lettura) e, solo su richiesta dell'utente, la apre");
    script!(ACT_GPUPREF, "act_gpupref", true, "Preferenza della scheda video per programma di Windows (registro dell'utente, solo il valore del programma indicato)");
    script!(BATTERY, "battery", true, "Batteria: capacità di progetto, capacità attuale e cicli, come li dichiara Windows (sola lettura)");
    script!(BOOT, "boot", true, "Durata degli ultimi avvii di Windows dal registro eventi (sola lettura)");
    script!(INTEGRITY, "integrity", true, "Controlli di integrità di Windows in sola lettura: stato dell'immagine, sfc /verifyonly, chkdsk senza correzione");
    script!(ACT_INTEGRITY, "act_integrity", true, "Riparazioni di Windows (immagine e sfc /scannow): solo su conferma, dopo un controllo che ha trovato un problema");
    script!(ACT_TRASH, "act_trash", true, "Sposta nel Cestino i file scelti dall'utente (non li elimina per sempre)");
    script!(RELIABILITY, "reliability", true, "Cronologia della stabilità di Windows: indice 1–10 ed eventi di affidabilità, come li tiene il Monitor affidabilità (sola lettura)");
    script!(BOOTSLOW, "bootslow", true, "Programmi, driver e servizi che hanno rallentato l'avvio, dal registro eventi di Windows (sola lettura)");
    script!(STARTUP_SIG, "startup_sig", true, "Firma digitale dei programmi all'avvio (sola lettura, solo su richiesta: Windows può contattare i server dei certificati)");
    script!(STEAMREQ, "steamreq", true, "Requisiti di sistema di un gioco da Steam (rete, solo con consenso esplicito)");
}

#[derive(Debug, Clone, Default)]
pub struct ExecOut {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub millis: u128,
}

impl ExecOut {
    pub fn ok(&self) -> bool {
        !self.timed_out && self.code == Some(0)
    }
}

#[cfg(windows)]
pub fn hide_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}
#[cfg(not(windows))]
pub fn hide_window(_cmd: &mut Command) {}

pub fn powershell_exe() -> PathBuf {
    crate::paths::system32().join("WindowsPowerShell").join("v1.0").join("powershell.exe")
}

/// Astrazione per eseguire script: permette di testare la logica di backup/ripristino con un
/// esecutore finto, senza Windows.
pub trait Runner: Send + Sync {
    fn available(&self) -> bool;
    fn run_json(&self, s: &Script, params: Option<&Value>, timeout: Duration) -> Result<Value>;
}

#[derive(Clone)]
pub struct Ps {
    scripts_dir: PathBuf,
    log: Arc<OpLog>,
    /// Cobalto è amministratore: gli script stanno nella cartella protetta e non ereditano ciò che un programma senza
    /// privilegi può aver preparato (moduli PowerShell dell'utente, variabili d'ambiente).
    hardened: bool,
}

impl Ps {
    pub fn new(scripts_dir: PathBuf, log: Arc<OpLog>) -> Ps {
        Ps { scripts_dir, log, hardened: false }
    }

    /// Come `new`, per un Cobalto amministratore: `scripts_dir` è dentro la cartella protetta (vedi `secure`).
    pub fn new_hardened(scripts_dir: PathBuf, log: Arc<OpLog>) -> Ps {
        Ps { scripts_dir, log, hardened: true }
    }

    fn command(&self, script: &Path) -> Command {
        let mut cmd = Command::new(powershell_exe());
        cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(script);
        if self.hardened {
            let (win, sys) = (crate::paths::windir(), crate::paths::system32());
            let mut path = sys.clone().into_os_string();
            path.push(";");
            path.push(&win);
            path.push(";");
            path.push(sys.join("Wbem"));
            cmd.env("SystemRoot", &win).env("windir", &win).env("PATH", path);
            // `Add-Type` compila nella cartella temporanea e poi carica il risultato: anche quella dev'essere protetta.
            cmd.env("TEMP", &self.scripts_dir).env("TMP", &self.scripts_dir);
        }
        cmd
    }

    pub fn available(&self) -> bool {
        cfg!(windows)
    }

    fn materialize(&self, s: &Script) -> Result<PathBuf> {
        let path = self.scripts_dir.join(format!("{}.ps1", s.name));
        let mut content = String::new();
        if self.hardened {
            content.push_str(SYSTEM_MODULES_ONLY);
        }
        if s.common {
            content.push_str(COMMON);
            content.push('\n');
        }
        content.push_str(s.body);
        // BOM UTF-8: Windows PowerShell 5.1 legge correttamente i caratteri non ASCII.
        let wanted = format!("\u{feff}{}", content.replace("\r\n", "\n").replace('\n', "\r\n"));
        let needs_write = std::fs::read_to_string(&path).map(|cur| cur != wanted).unwrap_or(true);
        if needs_write {
            // La cartella protetta non si ricrea mai da qui: nascerebbe con i permessi normali.
            if !self.hardened {
                std::fs::create_dir_all(&self.scripts_dir)?;
            }
            std::fs::write(&path, wanted).with_context(|| format!("scrittura script {}", path.display()))?;
        }
        Ok(path)
    }

    /// Esegue uno script e restituisce lo stdout. `quiet`: non scrive nel registro comandi
    /// (solo per sonde ripetute; gli errori vengono comunque registrati).
    pub fn run(&self, s: &Script, params: Option<&Value>, timeout: Duration, quiet: bool) -> Result<String> {
        if !self.available() {
            bail!("PowerShell non disponibile: il sistema operativo non è Windows");
        }
        let path = self.materialize(s)?;
        let mut cmd = self.command(&path);
        if let Some(p) = params {
            cmd.env("COBALTO_PARAMS", p.to_string());
        }
        let out = exec(cmd, timeout)?;
        let label = format!("powershell:{}", s.name);
        if out.ok() {
            if !quiet {
                self.log.record("info", "comando", &label, &format!("ok in {} ms — {}", out.millis, s.description));
            }
            Ok(out.stdout)
        } else {
            let why = if out.timed_out { "tempo scaduto".to_string() } else { format!("uscita {:?}: {}", out.code, first_line(&out.stderr)) };
            self.log.record("warn", "comando", &label, &why);
            Err(anyhow!("{} non riuscito ({})", s.name, why))
        }
    }

    pub fn run_json(&self, s: &Script, params: Option<&Value>, timeout: Duration) -> Result<Value> {
        let text = self.run(s, params, timeout, false)?;
        parse_json_output(&text).with_context(|| format!("risposta non valida da {}", s.name))
    }

    /// Avvia uno script persistente (la sonda) con stdout in pipe.
    pub fn spawn_persistent(&self, s: &Script) -> Result<Child> {
        if !self.available() {
            bail!("PowerShell non disponibile: il sistema operativo non è Windows");
        }
        let path = self.materialize(s)?;
        let mut cmd = self.command(&path);
        hide_window(&mut cmd);
        cmd.env("COBALTO_PARENT_PID", std::process::id().to_string());
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let child = cmd.spawn().context("avvio sonda PowerShell")?;
        self.log.record("info", "comando", &format!("powershell:{} (persistente)", s.name), s.description);
        Ok(child)
    }

    /// Programma esterno generico (powercfg, nvidia-smi, ping...), registrato nel log.
    pub fn exec_logged(&self, program: &str, args: &[&str], timeout: Duration, quiet: bool) -> Result<ExecOut> {
        let mut cmd = Command::new(program);
        cmd.args(args);
        let out = exec(cmd, timeout)?;
        if !quiet || !out.ok() {
            let level = if out.ok() { "info" } else { "warn" };
            self.log.record(level, "comando", &format!("{} {}", program, args.join(" ")), &format!("uscita {:?} in {} ms", out.code, out.millis));
        }
        Ok(out)
    }
}

impl Runner for Ps {
    fn available(&self) -> bool {
        Ps::available(self)
    }
    fn run_json(&self, s: &Script, params: Option<&Value>, timeout: Duration) -> Result<Value> {
        Ps::run_json(self, s, params, timeout)
    }
}

fn first_line(s: &str) -> String {
    s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(300).collect()
}

/// Estrae il primo documento JSON dall'output (ignora BOM e righe di avviso iniziali).
pub fn parse_json_output(text: &str) -> Result<Value> {
    let t = text.trim_start_matches('\u{feff}').trim();
    let start = t.find(['{', '[']).ok_or_else(|| anyhow!("nessun JSON nell'output"))?;
    let slice = &t[start..];
    let mut de = serde_json::Deserializer::from_str(slice).into_iter::<Value>();
    match de.next() {
        Some(Ok(v)) => Ok(v),
        Some(Err(e)) => Err(anyhow!(e)),
        None => Err(anyhow!("output vuoto")),
    }
}

/// Dopo la fine del programma, quanto aspettare che i suoi canali di uscita si chiudano: un programma avviato da lui e
/// ancora attivo può tenerli aperti anche per ore.
const DRAIN: Duration = Duration::from_secs(3);

/// Esegue un comando con timeout, finestra nascosta e output limitato. Allo scadere del tempo chiude il programma **e
/// tutti quelli che ha avviato**; in ogni caso ritorna entro `timeout` più un breve margine.
pub fn exec(mut cmd: Command, timeout: Duration) -> Result<ExecOut> {
    hide_window(&mut cmd);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let started = Instant::now();
    let mut child = cmd.spawn().context("avvio del comando")?;
    let tree = crate::winsys::ProcessTree::attach(&child);
    let out = Capture::start(child.stdout.take().ok_or_else(|| anyhow!("stdout non disponibile"))?);
    let err = Capture::start(child.stderr.take().ok_or_else(|| anyhow!("stderr non disponibile"))?);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if started.elapsed() >= timeout {
                    if let Some(t) = &tree {
                        t.kill();
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(e) => return Err(anyhow!(e)),
        }
    };
    let deadline = Instant::now() + DRAIN;
    let stdout = out.finish(deadline);
    let stderr = err.finish(deadline);
    Ok(ExecOut {
        code: status.and_then(|s| s.code()),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        timed_out,
        millis: started.elapsed().as_millis(),
    })
}

/// Lettura di un canale di uscita in un thread a parte. Non si aspetta mai il thread senza un limite di tempo.
struct Capture {
    buf: Arc<Mutex<Vec<u8>>>,
    done: mpsc::Receiver<()>,
}

impl Capture {
    fn start(mut r: impl Read + Send + 'static) -> Capture {
        let buf = Arc::new(Mutex::new(Vec::new()));
        let (tx, done) = mpsc::channel();
        let shared = buf.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 16384];
            loop {
                match r.read(&mut chunk) {
                    Ok(0) => break,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                    Ok(n) => {
                        let mut b = shared.lock().unwrap_or_else(|e| e.into_inner());
                        if b.len() + n <= MAX_OUTPUT {
                            b.extend_from_slice(&chunk[..n]);
                        }
                    }
                }
            }
            let _ = tx.send(());
        });
        Capture { buf, done }
    }

    /// Ciò che è arrivato alla chiusura del canale o, al più tardi, alla scadenza.
    fn finish(self, deadline: Instant) -> Vec<u8> {
        let _ = self.done.recv_timeout(deadline.saturating_duration_since(Instant::now()));
        std::mem::take(&mut *self.buf.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// `true` se il processo corrente ha un token amministrativo elevato.
/// Usa `whoami /groups`: il livello di integrità "High" (S-1-16-12288) compare solo con
/// token elevato.
pub fn is_elevated() -> bool {
    if !cfg!(windows) {
        return false;
    }
    let mut cmd = Command::new(if cfg!(windows) { crate::paths::system_exe("whoami.exe") } else { "whoami".into() });
    cmd.args(["/groups", "/fo", "csv", "/nh"]);
    match exec(cmd, Duration::from_secs(8)) {
        Ok(o) if o.ok() => o.stdout.contains("S-1-16-12288") || o.stdout.contains("S-1-16-16384"),
        _ => false,
    }
}

pub fn script_path(dir: &Path, s: &Script) -> PathBuf {
    dir.join(format!("{}.ps1", s.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La sonda persistente non deve sopravvivere a Cobalto: controlla il processo padre e smette di girare a vuoto se
    /// nessuno legge più l'uscita (altrimenti resterebbe attiva e terrebbe «in uso» la cartella da cui si è avviato Cobalto).
    #[test]
    fn probe_script_stops_when_cobalto_is_gone() {
        let body = scripts::PROBE.body;
        assert!(body.contains("COBALTO_PARENT_PID"), "la sonda deve ricevere il PID di Cobalto");
        assert!(body.contains("Get-Process -Id $parentPid"), "la sonda deve controllare che Cobalto sia ancora vivo");
        assert!(body.contains("exit 0"), "la sonda deve poter uscire da sola");
        let write = body.find("[Console]::Out.WriteLine").expect("scrittura dell'uscita");
        let before = &body[..write];
        assert!(before.rfind("try {").map(|t| before[t..].contains("'Stop'")).unwrap_or(false), "la scrittura va protetta da try con errori bloccanti, altrimenti un errore di pipe viene ignorato");
    }

    #[test]
    fn parses_json_with_bom_and_noise() {
        let v = parse_json_output("\u{feff}WARNING: roba\n{\"a\":1}").unwrap();
        assert_eq!(v["a"], 1);
        assert!(parse_json_output("niente").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn exec_captures_output_and_times_out() {
        let mut c = Command::new("sh");
        c.args(["-c", "echo ciao"]);
        let o = exec(c, Duration::from_secs(5)).unwrap();
        assert!(o.ok());
        assert_eq!(o.stdout.trim(), "ciao");
        let mut c = Command::new("sh");
        c.args(["-c", "sleep 5"]);
        let o = exec(c, Duration::from_millis(200)).unwrap();
        assert!(o.timed_out);
    }

    /// Il programma avviato ne avvia un altro che tiene aperta l'uscita (come PowerShell con sfc): il timeout vale per tutti.
    #[cfg(unix)]
    #[test]
    fn timeout_also_stops_the_programs_started_by_the_command() {
        let d = tempfile::tempdir().unwrap();
        let mark = d.path().join("vivo");
        let mut c = Command::new("sh");
        c.args(["-c", "echo prima; (sleep 2; touch \"$1\") ; true", "sh"]).arg(&mark);
        let t = Instant::now();
        let o = exec(c, Duration::from_millis(300)).unwrap();
        assert!(o.timed_out);
        assert_eq!(o.stdout.trim(), "prima", "ciò che era già stato scritto non si perde");
        assert!(t.elapsed() < Duration::from_millis(1500), "{:?}", t.elapsed());
        std::thread::sleep(Duration::from_millis(2300));
        assert!(!mark.exists(), "anche il secondo programma va chiuso");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_left_open_does_not_block_a_finished_command() {
        let mut c = Command::new("sh");
        c.args(["-c", "echo fatto; sleep 20 &"]);
        let t = Instant::now();
        let o = exec(c, Duration::from_secs(60)).unwrap();
        assert!(o.ok());
        assert_eq!(o.stdout.trim(), "fatto");
        assert!(t.elapsed() < Duration::from_secs(8), "{:?}", t.elapsed());
    }

    /// Stesso caso su Windows, con programmi di sistema innocui.
    #[cfg(windows)]
    #[test]
    fn timeout_also_stops_the_programs_started_by_the_command() {
        let mut c = Command::new(crate::paths::system_exe("cmd.exe"));
        c.args(["/c", "ping -n 20 127.0.0.1 & rem"]);
        let t = Instant::now();
        let o = exec(c, Duration::from_millis(1500)).unwrap();
        assert!(o.timed_out);
        // Senza il gruppo di processi si aspetterebbe tutto DRAIN, perché ping terrebbe aperta l'uscita.
        assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
    }

    #[test]
    fn hardened_scripts_use_only_windows_modules_and_never_recreate_the_folder() {
        let d = tempfile::tempdir().unwrap();
        let log = Arc::new(OpLog::new(Arc::new(crate::db::Db::open_in_memory().unwrap()), d.path().join("op.log")));
        let ps = Ps::new_hardened(d.path().to_path_buf(), log.clone());
        let text = std::fs::read_to_string(ps.materialize(&scripts::PROBE).unwrap()).unwrap();
        assert!(text.starts_with("\u{feff}$env:PSModulePath = \"$PSHOME\\Modules\"\r\n"), "{}", &text[..80]);
        let gone = d.path().join("sparita");
        assert!(Ps::new_hardened(gone.clone(), log.clone()).materialize(&scripts::PROBE).is_err());
        assert!(!gone.exists());
        let normal = Ps::new(d.path().join("normale"), log).materialize(&scripts::PROBE).unwrap();
        assert!(!std::fs::read_to_string(normal).unwrap().contains("PSModulePath"));
    }
}
