//! Tipi TypeScript dell'interfaccia, ricavati dalle strutture Rust (solo nei test: nel programma non entra nulla).
//!
//! Dopo aver cambiato una struttura: `COBALTO_AGGIORNA_TIPI=1 cargo test -p cobalto-core --lib bindings`. Senza la
//! variabile il test confronta soltanto, e in CI fallisce se il file non è aggiornato.

use ts_rs::{Config, TS};

macro_rules! declare {
    ($cfg:expr, $($t:ty),+ $(,)?) => { vec![$(<$t as TS>::decl($cfg)),+] };
}

#[test]
fn typescript_types_match_the_core() {
    let cfg = Config::new().with_large_int("number");
    let mut decls = declare!(
        &cfg,
        crate::autocheck::Config,
        crate::autocheck::Last,
        crate::autocheck::Info,
        crate::gamemode::Proc,
        crate::gamemode::PlanChange,
        crate::gamemode::Preview,
        crate::gamemode::Started,
        crate::gamemode::Stopped,
        crate::gamemode::Status,
        crate::thermal::Bands,
        crate::drivers::DriverCategory,
        crate::crashes::DumpFile,
        crate::storage::FileEntry,
        crate::lol::Integrity,
        crate::lol::LogFinding,
        crate::lol::SettingRow,
        crate::crashes::Suspect,
        crate::drivers::UpdateItem,
        crate::health::CheckClass,
        crate::health::CheckStatus,
        crate::model::AvProduct,
        crate::model::CollectionNote,
        crate::model::Confidence,
        crate::model::FirewallProfile,
        crate::model::PowerPlan,
        crate::model::PredictFailure,
        crate::nvtech::Rec,
        crate::nvtech::Tri,
        crate::reliability::Kind,
        crate::model::Sensor,
        crate::model::Device,
        crate::model::OsInfo,
        crate::model::CpuInfo,
        crate::model::GpuInfo,
        crate::model::RamModule,
        crate::model::MemoryInfo,
        crate::model::PhysicalDisk,
        crate::model::Volume,
        crate::model::BoardInfo,
        crate::model::NetAdapter,
        crate::model::DefenderStatus,
        crate::model::SecurityInfo,
        crate::model::PowerInfo,
        crate::model::GamingSettings,
        crate::model::Inventory,
        crate::diskverdict::DiskVerdict,
        crate::model::GpuLive,
        crate::model::LiveSample,
        crate::monitor::HistPoint,
        crate::monitor::LiveStats,
        crate::model::ProcInfo,
        crate::health::Check,
        crate::health::CategoryScore,
        crate::health::Factor,
        crate::health::Weights,
        crate::health::Thresholds,
        crate::health::HealthConfig,
        crate::health::HealthReport,
        crate::devices::AnalysisRow,
        crate::optimizer::ActionInfo,
        crate::optimizer::ScanOutput,
        crate::optimizer::ApplyOutcome,
        crate::backup::BackupRecord,
        crate::lists::StartupEntry,
        crate::lists::ServiceInfo,
        crate::lists::AppInfo,
        crate::storage::Entry,
        crate::storage::StorageScan,
        crate::drivers::DriverEntry,
        crate::drivers::ProblemDevice,
        crate::drivers::DriverScan,
        crate::drivers::UpdateScan,
        crate::stability::EventCount,
        crate::stability::StabilityReport,
        crate::games::Game,
        crate::games::Requirements,
        crate::session::SeriesPoint,
        crate::session::Drop,
        crate::session::SessionSummary,
        crate::session::Value2,
        crate::session::RecorderStatus,
        crate::diagnose::Hypothesis,
        crate::diagnose::Diagnosis,
        crate::lol::LolSettings,
        crate::lol::LolReport,
        crate::lol::RepairStep,
        crate::thermal::ThermalProfile,
        crate::oplog::LogEntry,
        crate::deepclean::Entry,
        crate::deepclean::ItemResult,
        crate::restore::RestoreStatus,
        crate::restore::RestoreOutcome,
        crate::crashes::Bugcheck,
        crate::crashes::FixAction,
        crate::crashes::FixStep,
        crate::crashes::FixPlan,
        crate::crashes::CrashReport,
        crate::tuning::TuneItem,
        crate::gametune::Change,
        crate::gametune::FilePlan,
        crate::gametune::ManualItem,
        crate::gametune::Pc,
        crate::nvidia::ManualSetting,
        crate::nvtech::GpuCaps,
        crate::nvtech::TechCard,
        crate::verdict::Finding,
        crate::verdict::Cause,
        crate::verdict::Component,
        crate::verdict::SessionRef,
        crate::verdict::Verdict,
        crate::solutions::Solution,
        crate::updates_overview::OverviewItem,
        crate::drivers::OfficialSource,
        crate::updates_overview::UpdatesOverview,
        crate::maintenance::Item,
        crate::history::Point,
        crate::history::Metric,
        crate::history::Trends,
        crate::integrity::Outcome,
        crate::updateinstall::Item,
        crate::updateinstall::Outcome,
        crate::tidy::FileItem,
        crate::tidy::DupGroup,
        crate::tidy::FileScan,
        crate::care::Guide,
        crate::monitor::Extreme,
        crate::monitor::Extremes,
        crate::reliability::Day,
        crate::reliability::Event,
        crate::reliability::Report,
        crate::bootslow::Culprit,
        crate::bootslow::BootSlow,
        crate::signatures::SigItem
    );
    decls.sort();
    let mut text =
        String::from("// GENERATO da crates/cobalto-core/src/bindings.rs: non modificare a mano.\n// Un valore `null` significa «non disponibile»: l'interfaccia non deve mai trasformarlo in 0.\n\n");
    for d in decls {
        text.push_str("export ");
        text.push_str(&d);
        text.push('\n');
    }
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/lib/bindings.ts");
    if std::env::var_os("COBALTO_AGGIORNA_TIPI").is_some() {
        std::fs::write(&file, &text).unwrap();
        return;
    }
    let current = std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n");
    assert!(current == text, "src/lib/bindings.ts non corrisponde al nucleo: rigeneralo con COBALTO_AGGIORNA_TIPI=1 (vedi bindings.rs)");
}
