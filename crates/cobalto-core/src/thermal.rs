//! Soglie termiche *per modello* (niente soglie universali).
//!
//! * GPU NVIDIA: le soglie arrivano dal driver (`nvidia-smi -q -x`: slowdown e max operativa),
//!   quindi sono dichiarate dal produttore per quel modello esatto → affidabilità alta.
//! * CPU: si parte dalla Tjunction/Tctl massima tipica della famiglia (scheda tecnica
//!   Intel ARK / AMD) e se ne derivano tre fasce relative. L'affidabilità è "media" o "bassa"
//!   perché il valore esatto dipende dallo SKU: lo diciamo sempre all'utente.
//! * Dischi: se Windows dichiara la temperatura massima del disco si usa quella; altrimenti
//!   valori prudenti per tipo di supporto, marcati a bassa affidabilità.

use crate::model::Confidence;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ThermalProfile {
    /// Temperatura massima di riferimento (°C).
    pub tmax: f64,
    pub bands: Bands,
    pub confidence: Confidence,
    /// Da dove viene il numero, in italiano semplice.
    pub source: String,
    /// Pagina ufficiale dove verificare lo SKU esatto.
    pub verify_url: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Bands {
    /// Da qui in su: "caldo ma normale sotto carico".
    pub warm: f64,
    /// Da qui in su (se sostenuta): "alta, verifica il raffreddamento".
    pub high: f64,
    /// Da qui in su: "vicino al limite, throttling probabile".
    pub critical: f64,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TempState {
    Normal,
    Warm,
    High,
    Critical,
}

impl Bands {
    /// Fasce relative a una temperatura massima: −20 / −10 / −5 °C.
    pub fn from_tmax(tmax: f64) -> Bands {
        Bands { warm: tmax - 20.0, high: tmax - 10.0, critical: tmax - 5.0 }
    }
    pub fn classify(&self, t: f64) -> TempState {
        if t >= self.critical {
            TempState::Critical
        } else if t >= self.high {
            TempState::High
        } else if t >= self.warm {
            TempState::Warm
        } else {
            TempState::Normal
        }
    }
}

fn profile(tmax: f64, confidence: Confidence, source: &str, url: &str) -> ThermalProfile {
    ThermalProfile { tmax, bands: Bands::from_tmax(tmax), confidence, source: source.into(), verify_url: url.into() }
}

const ARK: &str = "https://www.intel.com/content/www/us/en/products/overview.html";
const AMD_SPECS: &str = "https://www.amd.com/en/products/specifications/processors.html";

/// Estrae (serie, suffisso) dal nome di un Ryzen: "AMD Ryzen 7 5800X3D 8-Core" → (5800, "X3D").
pub(crate) fn ryzen_model(lower: &str) -> Option<(u32, String)> {
    let idx = lower.find("ryzen")?;
    for tok in lower[idx..].split_whitespace().skip(1) {
        let digits: String = tok.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.len() == 4 {
            let suffix: String = tok.chars().skip(4).collect();
            return Some((digits.parse().ok()?, suffix));
        }
    }
    None
}

pub fn cpu_profile(name: &str) -> ThermalProfile {
    let n = name.to_lowercase();
    if n.contains("intel") && n.contains("core") && n.contains("ultra") {
        return profile(105.0, Confidence::Low, "Famiglia Intel Core Ultra: Tjunction tipica 105 °C (alcuni modelli mobili 110 °C)", ARK);
    }
    if n.contains("intel") && n.contains("core") {
        return profile(100.0, Confidence::Medium, "Famiglia Intel Core: Tjunction massima tipica 100 °C", ARK);
    }
    if n.contains("ryzen") {
        if let Some((series, suffix)) = ryzen_model(&n) {
            let sfx = suffix.to_uppercase();
            let mobile = sfx.starts_with('H') || sfx.starts_with('U');
            if mobile {
                return profile(95.0, Confidence::Low, "Ryzen mobile: limite tipico 95 °C (alcuni modelli fino a 105 °C)", AMD_SPECS);
            }
            let family = series / 1000;
            return match family {
                7 if sfx.contains("X3D") => profile(89.0, Confidence::Medium, "Ryzen 7000 con 3D V-Cache: limite dichiarato circa 89 °C", AMD_SPECS),
                9 | 7 => profile(95.0, Confidence::Medium, "Ryzen 7000/9000: Tctl massima tipica 95 °C", AMD_SPECS),
                5 => profile(90.0, Confidence::Low, "Ryzen 5000: limite 90–95 °C a seconda del modello (usato il più prudente)", AMD_SPECS),
                3 => profile(90.0, Confidence::Low, "Ryzen 3000: limite 90–95 °C a seconda del modello (usato il più prudente)", AMD_SPECS),
                _ => profile(90.0, Confidence::Low, "Famiglia Ryzen: valore prudente generico", AMD_SPECS),
            };
        }
        return profile(90.0, Confidence::Low, "Ryzen: modello non riconosciuto, valore prudente generico", AMD_SPECS);
    }
    profile(90.0, Confidence::Low, "Modello non riconosciuto: soglia generica prudente (non specifica per questa CPU)", "")
}

/// Soglie per la GPU. Se il driver dichiara i limiti (NVIDIA) vengono usati quelli.
pub fn gpu_profile(slowdown_c: Option<f64>, max_operating_c: Option<f64>) -> ThermalProfile {
    if let Some(m) = max_operating_c.or(slowdown_c).filter(|v| *v > 40.0 && *v < 130.0) {
        return profile(m, Confidence::High, "Limite dichiarato dal driver della scheda video (nvidia-smi)", "https://www.nvidia.com/en-us/geforce/graphics-cards/");
    }
    profile(90.0, Confidence::Low, "Soglia generica: questo produttore non espone il limite del modello", "")
}

pub fn disk_profile(media: &str, bus: &str, declared_max: Option<f64>) -> ThermalProfile {
    if let Some(m) = declared_max.filter(|v| *v > 30.0 && *v < 120.0) {
        return profile(m, Confidence::Medium, "Temperatura massima dichiarata dal disco a Windows", "");
    }
    let m = media.to_lowercase();
    if m.contains("hdd") || m.contains("unspecified") && !bus.to_lowercase().contains("nvme") {
        return profile(60.0, Confidence::Low, "Disco meccanico: i produttori indicano di solito 55–60 °C come massimo operativo", "");
    }
    profile(85.0, Confidence::Low, "SSD: i produttori indicano di solito 70–85 °C come massimo operativo", "")
}

pub fn state_label(s: TempState) -> &'static str {
    match s {
        TempState::Normal => "Normale",
        TempState::Warm => "Calda ma normale sotto carico",
        TempState::High => "Alta",
        TempState::Critical => "Vicina al limite",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intel_core_uses_100() {
        let p = cpu_profile("12th Gen Intel(R) Core(TM) i7-12700K");
        assert_eq!(p.tmax, 100.0);
        assert_eq!(p.bands.critical, 95.0);
        assert_eq!(p.bands.classify(72.0), TempState::Normal);
        assert_eq!(p.bands.classify(83.0), TempState::Warm);
        assert_eq!(p.bands.classify(91.0), TempState::High);
        assert_eq!(p.bands.classify(97.0), TempState::Critical);
    }

    #[test]
    fn ryzen_families_differ_and_say_how_sure_we_are() {
        assert_eq!(cpu_profile("AMD Ryzen 7 7800X3D 8-Core Processor").tmax, 89.0);
        assert_eq!(cpu_profile("AMD Ryzen 9 7950X 16-Core Processor").tmax, 95.0);
        let p = cpu_profile("AMD Ryzen 5 5600X 6-Core Processor");
        assert_eq!(p.tmax, 90.0);
        assert_eq!(p.confidence, Confidence::Low);
        assert_eq!(cpu_profile("AMD Ryzen 7 5800H with Radeon Graphics").tmax, 95.0);
    }

    #[test]
    fn unknown_cpu_is_flagged_generic() {
        let p = cpu_profile("Processore Misterioso 3000");
        assert_eq!(p.confidence, Confidence::Low);
        assert!(p.source.contains("generica"));
    }

    #[test]
    fn gpu_prefers_driver_limits() {
        let p = gpu_profile(Some(95.0), Some(92.0));
        assert_eq!(p.tmax, 92.0);
        assert_eq!(p.confidence, Confidence::High);
        assert_eq!(gpu_profile(None, None).confidence, Confidence::Low);
    }

    #[test]
    fn disk_declared_limit_wins() {
        assert_eq!(disk_profile("SSD", "NVMe", Some(75.0)).tmax, 75.0);
        assert_eq!(disk_profile("HDD", "SATA", None).tmax, 60.0);
    }
}
