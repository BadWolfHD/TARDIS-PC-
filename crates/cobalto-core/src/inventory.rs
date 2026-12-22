//! Raccolta dell'inventario: PowerShell/CIM per ciò che solo Windows sa dire (modello RAM,
//! BIOS, SMART, driver...) e `sysinfo` per ciò che è portabile (CPU, RAM, volumi).
//! Ogni sezione mancante produce una nota che spiega perché, mai un valore inventato.

use crate::db::now_ms;
use crate::model::*;
use crate::ps::{scripts, Ps};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::Duration;
use sysinfo::{DiskKind, Disks, System};

fn section<T: DeserializeOwned + Default>(root: &Value, key: &str, notes: &mut Vec<CollectionNote>) -> T {
    match root.get(key) {
        None | Some(Value::Null) => T::default(),
        Some(v) => match serde_json::from_value::<T>(v.clone()) {
            Ok(t) => t,
            Err(e) => {
                notes.push(CollectionNote { section: key.into(), message: format!("risposta di Windows non interpretabile: {e}") });
                T::default()
            }
        },
    }
}

/// Interpreta il JSON prodotto da `inventory.ps1` riempiendo `inv`.
pub fn apply_inventory_json(inv: &mut Inventory, root: &Value) {
    let mut notes = Vec::new();
    inv.os = section(root, "os", &mut notes);
    inv.cpu = section(root, "cpu", &mut notes);
    inv.gpus = match root.get("gpus") {
        Some(v) => crate::lenient::lv::deserialize(v.clone()).unwrap_or_default(),
        None => Vec::new(),
    };
    inv.memory = section(root, "memory", &mut notes);
    inv.board = section(root, "board", &mut notes);
    let disks: DisksSection = section(root, "disks", &mut notes);
    inv.disks = disks.physical;
    inv.predict_failure = disks.predict;
    inv.predict_error = disks.predict_error;
    inv.network = match root.get("network") {
        Some(v) => crate::lenient::lv::deserialize(v.clone()).unwrap_or_default(),
        None => Vec::new(),
    };
    inv.security = section(root, "security", &mut notes);
    inv.power = section(root, "power", &mut notes);
    inv.gaming = section(root, "gaming", &mut notes);
    if let Some(Value::Object(errs)) = root.get("errors") {
        for (k, v) in errs {
            let msg = v.as_str().unwrap_or("errore sconosciuto");
            notes.push(CollectionNote { section: k.clone(), message: friendly_error(k, msg) });
        }
    }
    for g in &mut inv.gpus {
        g.is_integrated = guess_integrated(&g.name);
    }
    // Mappa lettere di unità → numero disco fisico.
    let letters: DisksSection = section(root, "disks", &mut Vec::new());
    for v in &mut inv.volumes {
        let letter = v.mount.chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_default();
        v.disk_number = letters.letters.iter().find(|l| l.letter.eq_ignore_ascii_case(&letter)).and_then(|l| l.disk);
    }
    inv.notes.extend(notes);
}

fn friendly_error(section: &str, msg: &str) -> String {
    let lower = msg.to_lowercase();
    if lower.contains("access") && lower.contains("denied") || lower.contains("accesso negato") || lower.contains("privilege") {
        format!("{msg} — servono privilegi di amministratore per leggere questa sezione")
    } else if lower.contains("not found") || lower.contains("non è stato trovato") || lower.contains("is not recognized") {
        format!("{msg} — componente non presente su questo sistema")
    } else {
        let _ = section;
        msg.to_string()
    }
}

pub fn guess_integrated(name: &str) -> Option<bool> {
    let n = name.to_lowercase();
    if n.contains("microsoft basic") || n.contains("remote display") || n.contains("virtual") {
        return None;
    }
    if n.contains("geforce")
        || n.contains("nvidia")
        || n.contains("quadro")
        || n.contains("radeon rx")
        || n.contains("radeon pro")
        || n.contains(" arc ")
        || n.contains("arc(tm)")
        || n.contains("intel arc")
    {
        return Some(false);
    }
    if n.contains("uhd graphics")
        || n.contains("hd graphics")
        || n.contains("iris")
        || n.ends_with("radeon(tm) graphics")
        || n.ends_with("radeon graphics")
        || n.contains("vega") && n.contains("graphics")
    {
        return Some(true);
    }
    None
}

/// Parte portabile: nomi, core, RAM totale, volumi.
pub fn fill_from_sysinfo(inv: &mut Inventory) {
    let mut sys = System::new();
    sys.refresh_cpu_all();
    sys.refresh_memory();
    if inv.cpu.name.is_empty() {
        if let Some(c) = sys.cpus().first() {
            inv.cpu.name = c.brand().trim().to_string();
            inv.cpu.manufacturer = c.vendor_id().to_string();
        }
    }
    if inv.cpu.threads.is_none() {
        inv.cpu.threads = Some(sys.cpus().len() as u64);
    }
    if inv.cpu.cores.is_none() {
        inv.cpu.cores = sys.physical_core_count().map(|x| x as u64);
    }
    if inv.cpu.arch_code.is_none() {
        let arch = System::cpu_arch();
        inv.cpu.arch_code = match arch.as_str() {
            "x86_64" | "amd64" => Some(9),
            "aarch64" | "arm64" => Some(12),
            "x86" | "i686" => Some(0),
            _ => None,
        };
    }
    inv.memory.total_bytes = sys.total_memory();
    if inv.os.hostname.is_empty() {
        inv.os.hostname = System::host_name().unwrap_or_default();
    }
    if inv.os.caption.is_empty() {
        inv.os.caption = System::long_os_version().or_else(System::name).unwrap_or_default();
    }
    if inv.os.version.is_empty() {
        inv.os.version = System::os_version().unwrap_or_default();
    }
    if inv.os.build.is_empty() {
        inv.os.build = System::kernel_version().unwrap_or_default();
    }
    if inv.os.arch.is_empty() {
        inv.os.arch = System::cpu_arch();
    }
    if inv.os.last_boot_ms.is_none() {
        let b = System::boot_time();
        if b > 0 {
            inv.os.last_boot_ms = Some(b as i64 * 1000);
        }
    }
    inv.volumes = volumes();
}

pub fn volumes() -> Vec<Volume> {
    let disks = Disks::new_with_refreshed_list();
    let mut out: Vec<Volume> = disks
        .list()
        .iter()
        .filter(|d| d.total_space() > 0)
        .filter(|d| {
            // Su Linux di sviluppo evitiamo i file system virtuali.
            let fs = d.file_system().to_string_lossy().to_lowercase();
            !matches!(fs.as_str(), "tmpfs" | "devtmpfs" | "overlay" | "squashfs" | "proc" | "sysfs" | "cgroup" | "cgroup2")
        })
        .map(|d| Volume {
            mount: d.mount_point().to_string_lossy().to_string(),
            label: d.name().to_string_lossy().to_string(),
            fs: d.file_system().to_string_lossy().to_string(),
            total_bytes: d.total_space(),
            free_bytes: d.available_space(),
            removable: d.is_removable(),
            kind: match d.kind() {
                DiskKind::SSD => "SSD".into(),
                DiskKind::HDD => "HDD".into(),
                _ => "sconosciuto".into(),
            },
            disk_number: None,
        })
        .collect();
    out.sort_by(|a, b| a.mount.cmp(&b.mount));
    out.dedup_by(|a, b| a.mount == b.mount);
    out
}

/// Raccoglie l'inventario completo. Può richiedere alcuni secondi su Windows.
pub fn collect(ps: &Ps, is_admin: bool) -> Inventory {
    let mut inv = Inventory { collected_ms: now_ms(), is_windows: cfg!(windows), is_admin, ..Default::default() };
    fill_from_sysinfo(&mut inv);
    if ps.available() {
        match ps.run_json(&scripts::INVENTORY, None, Duration::from_secs(120)) {
            Ok(root) => {
                let total = inv.memory.total_bytes;
                let vols = std::mem::take(&mut inv.volumes);
                let sys_os = std::mem::take(&mut inv.os);
                let sys_cpu = std::mem::take(&mut inv.cpu);
                apply_inventory_json(&mut inv, &root);
                inv.volumes = vols;
                inv.memory.total_bytes = total;
                // Dove PowerShell non ha risposto, mantieni i dati di sysinfo.
                if inv.os.hostname.is_empty() {
                    inv.os = sys_os;
                }
                if inv.cpu.name.is_empty() {
                    inv.cpu = sys_cpu;
                }
                // Rimappa le lettere sui volumi (apply_inventory_json lavorava su volumes vuoti).
                if let Ok(disks) = serde_json::from_value::<DisksSection>(root.get("disks").cloned().unwrap_or(Value::Null)) {
                    for v in &mut inv.volumes {
                        let letter = v.mount.chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_default();
                        v.disk_number = disks.letters.iter().find(|l| l.letter.eq_ignore_ascii_case(&letter)).and_then(|l| l.disk);
                    }
                }
            }
            Err(e) => inv.notes.push(CollectionNote { section: "inventario".into(), message: format!("lettura dettagliata di Windows non riuscita: {e:#}") }),
        }
    } else {
        inv.notes.push(CollectionNote {
            section: "piattaforma".into(),
            message: "Questo sistema non è Windows: BIOS, moduli RAM, SMART, driver e impostazioni di Windows non sono disponibili. Sono mostrati solo i dati portabili.".into(),
        });
    }
    inv
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "os": {"caption":"Microsoft Windows 11 Pro","version":"10.0.22631","build":"22631","arch":"64-bit","hostname":"PC-DANIELE","user":"daniele","last_boot_ms":1766000000000,"is_laptop":false,"manufacturer":"ASUS","model":"System Product Name"},
      "cpu": {"name":"AMD Ryzen 5 5600X 6-Core Processor","manufacturer":"AuthenticAMD","cores":6,"threads":12,"max_mhz":3701,"l2_kb":3072,"l3_kb":32768,"socket":"AM4","arch_code":9,"virtualization":true,"sockets":1,"microcode":"0xA201016"},
      "gpus": {"name":"NVIDIA GeForce RTX 3060","vendor":"NVIDIA","driver_version":"32.0.15.6094","driver_date_ms":1730000000000,"vram_bytes":12884901888,"adapter_ram":4293918720,"h_res":2560,"v_res":1440,"refresh_hz":165,"pnp":"PCI\\VEN_10DE","status":"OK"},
      "memory": {"modules":[{"slot":"DIMM_A2","capacity":17179869184,"speed":3600,"configured":3600,"manufacturer":"Corsair","part":"CMK32GX4M2D3600C18 ","smbios_type":26},{"slot":"DIMM_B2","capacity":"17179869184","speed":3600,"configured":3600,"smbios_type":26}],"slots":4,"max_kb":134217728},
      "board": {"manufacturer":"ASUSTeK COMPUTER INC.","product":"TUF GAMING B550-PLUS","bios_version":"3607","bios_date_ms":1700000000000},
      "disks": {"physical":[{"number":"0","name":"Samsung SSD 970 EVO","media":"SSD","bus":"NVMe","size":500107862016,"health":"Healthy","op":"OK","temp":38,"wear":4,"poh":6100,"read_err":0},{"number":"1","name":"WDC HDD","media":"HDD","bus":"SATA","size":2000398934016,"health":"Warning"}],
                "letters":[{"letter":"C","disk":0},{"letter":"D","disk":1}],"predict":[],"predict_error":"Accesso negato"},
      "network": {"name":"Ethernet","desc":"Realtek","speed_bps":1000000000,"media":"802.3","status":"Up"},
      "security": {"defender":{"enabled":true,"realtime":true,"sig_age_days":1},"av_products":[{"name":"Windows Defender","state":397568}],"firewall":[{"name":"Domain","enabled":true},{"name":"Private","enabled":true},{"name":"Public","enabled":false}],"uac":1,"secure_boot":true,"reboot_pending":false,"last_update_ms":1765000000000},
      "power": {"active_guid":"381b4222-f694-41f0-9685-ff5bb260df2e","active_name":"Bilanciato","plans":[{"guid":"381b4222-f694-41f0-9685-ff5bb260df2e","name":"Bilanciato"}],"has_battery":false},
      "gaming": {"game_mode_auto":null,"dvr_enabled":0,"app_capture":1,"hags":2},
      "errors": {"network":"Accesso negato"}
    }"#;

    #[test]
    fn parses_realistic_windows_inventory() {
        let root: Value = serde_json::from_str(SAMPLE).unwrap();
        let mut inv = Inventory::default();
        inv.volumes = vec![Volume { mount: "C:\\".into(), ..Default::default() }, Volume { mount: "D:\\".into(), ..Default::default() }];
        apply_inventory_json(&mut inv, &root);
        assert_eq!(inv.cpu.name, "AMD Ryzen 5 5600X 6-Core Processor");
        assert_eq!(inv.cpu.architecture_label(), "x64");
        assert_eq!(inv.cpu.microcode, "0xA201016");
        assert_eq!(inv.gpus.len(), 1);
        assert_eq!(inv.gpus[0].vram_bytes, Some(12884901888));
        assert_eq!(inv.gpus[0].is_integrated, Some(false));
        assert_eq!(inv.memory.modules.len(), 2);
        assert_eq!(inv.memory.modules[0].type_label(), "DDR4");
        assert_eq!(inv.memory.modules[1].capacity, Some(17179869184)); // arrivato come stringa
        assert_eq!(inv.disks.len(), 2);
        assert_eq!(inv.disks[0].temp, Some(38.0));
        assert!(inv.disks[1].temp.is_none()); // mancante = sconosciuto, non zero
        assert_eq!(inv.volumes[1].disk_number, Some(1));
        assert_eq!(inv.network.len(), 1); // oggetto singolo → vettore
        assert_eq!(inv.security.firewall.iter().filter(|f| f.enabled == Some(false)).count(), 1);
        assert_eq!(inv.security.av_products[0].realtime_on(), Some(true));
        assert!(inv.gaming.game_mode_auto.is_none());
        assert_eq!(inv.gaming.dvr_enabled, Some(0));
        assert!(inv.notes.iter().any(|n| n.section == "network" && n.message.contains("amministratore")));
    }

    #[test]
    fn integrated_detection_is_conservative() {
        assert_eq!(guess_integrated("Intel(R) UHD Graphics 770"), Some(true));
        assert_eq!(guess_integrated("AMD Radeon(TM) Graphics"), Some(true));
        assert_eq!(guess_integrated("AMD Radeon RX 6700 XT"), Some(false));
        assert_eq!(guess_integrated("Microsoft Basic Display Adapter"), None);
        assert_eq!(guess_integrated("Scheda sconosciuta"), None);
    }

    #[test]
    fn sysinfo_fills_basics_on_any_platform() {
        let mut inv = Inventory::default();
        fill_from_sysinfo(&mut inv);
        assert!(inv.memory.total_bytes > 0);
        assert!(inv.cpu.threads.unwrap_or(0) >= 1);
    }
}
