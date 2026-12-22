//! Classificazione informativa dei processi. Serve a due cose: spiegare all'utente cosa sta
//! consumando risorse e **proteggere** i processi che non devono mai essere chiusi dal programma.

pub struct Class {
    pub id: &'static str,
    pub label: &'static str,
    pub note: &'static str,
    pub closable: bool,
}

const SYSTEM: Class = Class { id: "system", label: "Windows", note: "Componente di Windows: Cobalto non permette di chiuderlo.", closable: false };
const SECURITY: Class = Class { id: "security", label: "Sicurezza", note: "Programma di sicurezza: non viene mai chiuso da Cobalto.", closable: false };
const DRIVER: Class =
    Class { id: "driver", label: "Driver / hardware", note: "Servizio del driver o del produttore hardware: chiuderlo può togliere funzioni (video, audio, rete).", closable: false };
const BROWSER: Class = Class { id: "browser", label: "Browser", note: "I browser usano molta RAM con molte schede aperte. Chiuderlo fa perdere schede non salvate.", closable: true };
const LAUNCHER: Class = Class { id: "launcher", label: "Launcher di giochi", note: "Launcher/negozio di giochi: spesso resta attivo in background con aggiornamenti e overlay.", closable: true };
const COMM: Class = Class { id: "communication", label: "Comunicazione", note: "Chat e videochiamate: consumano RAM/CPU anche in background e possono avere overlay in gioco.", closable: true };
const OVERLAY: Class =
    Class { id: "overlay", label: "Overlay / registrazione", note: "Overlay, monitoraggio o registrazione dello schermo: possono ridurre gli FPS o creare conflitti tra loro.", closable: true };
const SYNC: Class = Class { id: "sync", label: "Sincronizzazione / aggiornamenti", note: "Sincronizzazione file o aggiornatori: possono usare disco e rete in momenti inopportuni.", closable: true };
const PERIPH: Class = Class { id: "peripheral", label: "Software periferiche / RGB", note: "Software di tastiere, mouse o luci RGB: a volte molto pesante rispetto all'utilità.", closable: true };
const GAME: Class = Class { id: "game", label: "Gioco", note: "Gioco in esecuzione.", closable: true };
const COBALTO: Class = Class { id: "cobalto", label: "Cobalto", note: "Questo programma.", closable: false };
const OTHER: Class = Class { id: "other", label: "Applicazione", note: "", closable: true };

const PROTECTED_NAMES: &[&str] = &[
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "winlogon.exe",
    "dwm.exe",
    "explorer.exe",
    "fontdrvhost.exe",
    "audiodg.exe",
    "spoolsv.exe",
    "taskhostw.exe",
    "sihost.exe",
    "ctfmon.exe",
    "runtimebroker.exe",
    "searchhost.exe",
    "searchindexer.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "textinputhost.exe",
    "conhost.exe",
    "wmiprvse.exe",
    "dllhost.exe",
    "taskmgr.exe",
    "wudfhost.exe",
    "dasHost.exe",
    "applicationframehost.exe",
    "lockapp.exe",
    "systemsettings.exe",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
    "smartscreen.exe",
    "backgroundtaskhost.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "msdtc.exe",
    "unsecapp.exe",
    "sppsvc.exe",
    "wlanext.exe",
    "dashost.exe",
];

const DRIVER_HINTS: &[&str] = &[
    "nvcontainer",
    "nvdisplay.container",
    "nvidia web helper",
    "nvtelemetry",
    "radeonsoftware",
    "amdrssrcext",
    "amdrsserv",
    "atieclxx",
    "atiesrxx",
    "igfxem",
    "igfxcuiservice",
    "intelcphecisvc",
    "realtek",
    "rtkaudservice",
    "rtkuwp",
    "waves",
    "nahimic",
    "sonicstudio",
    "dolby",
    "killer",
    "intel(r)",
    "ipf_helper",
    "esif_uf",
    "dptf",
];

const SECURITY_HINTS: &[&str] = &[
    "avast",
    "avgui",
    "avgsvc",
    "avp.exe",
    "kaspersky",
    "mcafee",
    "mcshield",
    "norton",
    "nortonsecurity",
    "bdagent",
    "bitdefender",
    "eset",
    "ekrn",
    "malwarebytes",
    "mbamservice",
    "sophos",
    "windowsdefender",
];

fn contains_any(hay: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| hay.contains(n))
}

/// `name` è il nome del file eseguibile ("chrome.exe"); `exe` il percorso completo se noto.
pub fn classify(name: &str, exe: Option<&str>) -> Class {
    let n = name.to_lowercase();
    let path = exe.unwrap_or("").to_lowercase().replace('/', "\\");

    if n.starts_with("cobalto") || n == "cobalto.exe" {
        return COBALTO;
    }
    if PROTECTED_NAMES.iter().any(|p| n == p.to_lowercase()) || path.starts_with(r"c:\windows\") && !path.contains(r"\temp\") {
        return SYSTEM;
    }
    if contains_any(&n, SECURITY_HINTS) {
        return SECURITY;
    }
    if contains_any(&n, DRIVER_HINTS) {
        return DRIVER;
    }
    if matches!(n.as_str(), "league of legends.exe" | "valorant-win64-shipping.exe" | "cs2.exe" | "fortniteclient-win64-shipping.exe" | "dota2.exe" | "overwatch.exe" | "gta5.exe") {
        return GAME;
    }
    if matches!(n.as_str(), "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "vivaldi.exe" | "arc.exe") {
        return BROWSER;
    }
    if matches!(
        n.as_str(),
        "steam.exe"
            | "steamwebhelper.exe"
            | "steamservice.exe"
            | "epicgameslauncher.exe"
            | "epicwebhelper.exe"
            | "battle.net.exe"
            | "agent.exe"
            | "eadesktop.exe"
            | "origin.exe"
            | "galaxyclient.exe"
            | "ubisoftconnect.exe"
            | "upc.exe"
            | "uplaywebcore.exe"
            | "riotclientservices.exe"
            | "riotclientux.exe"
            | "riotclientuxrender.exe"
            | "leagueclient.exe"
            | "leagueclientux.exe"
            | "leagueclientuxrender.exe"
            | "xboxpcapp.exe"
            | "gamingservices.exe"
    ) {
        return LAUNCHER;
    }
    if matches!(
        n.as_str(),
        "discord.exe" | "ms-teams.exe" | "teams.exe" | "slack.exe" | "zoom.exe" | "skype.exe" | "telegram.exe" | "whatsapp.exe" | "signal.exe" | "teamspeak3.exe" | "ts3client_win64.exe"
    ) {
        return COMM;
    }
    if matches!(
        n.as_str(),
        "obs64.exe"
            | "obs32.exe"
            | "rtss.exe"
            | "rtsshooksloader64.exe"
            | "msiafterburner.exe"
            | "overwolf.exe"
            | "overwolfbrowser.exe"
            | "overwolfhelper.exe"
            | "gamebarftserver.exe"
            | "gamebar.exe"
            | "gamebarpresencewriter.exe"
            | "nvidia share.exe"
            | "nvsphelper64.exe"
            | "nvidia overlay.exe"
            | "medal.exe"
            | "streamlabs desktop.exe"
            | "hwinfo64.exe"
            | "hwmonitor.exe"
            | "gpu-z.exe"
            | "cam.exe"
    ) {
        return OVERLAY;
    }
    if matches!(
        n.as_str(),
        "onedrive.exe"
            | "dropbox.exe"
            | "googledrivefs.exe"
            | "googleupdate.exe"
            | "microsoftedgeupdate.exe"
            | "adobeupdateservice.exe"
            | "jusched.exe"
            | "creative cloud.exe"
            | "ccxprocess.exe"
            | "acrotray.exe"
    ) {
        return SYNC;
    }
    if matches!(
        n.as_str(),
        "icue.exe"
            | "lghub.exe"
            | "lghub_agent.exe"
            | "razer synapse 3.exe"
            | "razercentral.exe"
            | "razer central.exe"
            | "signalrgb.exe"
            | "armourycrate.service.exe"
            | "armourycrate.usersessionhelper.exe"
            | "steelseriesgg.exe"
            | "steelseriesengine.exe"
            | "nzxt cam.exe"
            | "openrgb.exe"
            | "mystic light.exe"
            | "msi center.exe"
    ) {
        return PERIPH;
    }
    OTHER
}

/// Software noto per interferire con i giochi (overlay multipli, registrazione, monitoraggio).
pub fn interference_candidates(names: &[String]) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    for n in names {
        let c = classify(n, None);
        if c.id == "overlay" || c.id == "peripheral" || c.id == "sync" || c.id == "communication" {
            out.push((n.clone(), c.label));
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_components_are_protected() {
        for n in ["svchost.exe", "csrss.exe", "explorer.exe", "dwm.exe", "System", "MsMpEng.exe"] {
            assert!(!classify(n, None).closable, "{n} deve essere protetto");
        }
        assert!(!classify("qualcosa.exe", Some(r"C:\Windows\System32\qualcosa.exe")).closable);
        assert!(!classify("cobalto.exe", None).closable);
        assert!(!classify("avgui.exe", None).closable);
    }

    #[test]
    fn user_apps_are_classified() {
        assert_eq!(classify("chrome.exe", None).id, "browser");
        assert_eq!(classify("Discord.exe", None).id, "communication");
        assert_eq!(classify("RTSS.exe", None).id, "overlay");
        assert_eq!(classify("steam.exe", None).id, "launcher");
        assert_eq!(classify("League of Legends.exe", None).id, "game");
        assert_eq!(classify("blocconote.exe", None).id, "other");
        assert!(classify("chrome.exe", None).closable);
    }

    #[test]
    fn interference_list_only_contains_known_classes() {
        let names = vec!["Discord.exe".to_string(), "svchost.exe".to_string(), "RTSS.exe".to_string(), "boh.exe".to_string()];
        let c = interference_candidates(&names);
        assert_eq!(c.len(), 2);
    }
}
