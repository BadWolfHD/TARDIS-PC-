//! Cobalto — nucleo applicativo (nessuna dipendenza da Tauri).
// Nei test si parte da un valore predefinito e si cambia solo ciò che conta per il caso.
#![cfg_attr(test, allow(clippy::field_reassign_with_default))]

pub mod app;
pub mod autocheck;
pub mod backup;
pub mod battery;
#[cfg(test)]
mod bindings;
pub mod bootslow;
pub mod care;
pub mod cleaner;
pub mod components;
pub mod crashes;
pub mod db;
pub mod deepclean;
pub mod devices;
pub mod diagnose;
pub mod diagnostics;
pub mod diskverdict;
pub mod drivers;
pub mod gamemode;
pub mod games;
pub mod gametune;
pub mod health;
pub mod history;
pub mod integrity;
pub mod inventory;
pub mod lenient;
pub mod lists;
pub mod lol;
pub mod maintenance;
pub mod model;
pub mod monitor;
pub mod notices;
pub mod nvidia;
pub mod nvtech;
pub mod oplog;
pub mod optimizer;
pub mod paths;
pub mod processes;
pub mod ps;
pub mod reliability;
pub mod report;
pub mod restore;
pub mod secure;
pub mod sensors;
pub mod session;
pub mod signatures;
pub mod solutions;
pub mod stability;
pub mod storage;
pub mod thermal;
pub mod tidy;
pub mod tuning;
pub mod updateinstall;
pub mod updates_overview;
pub mod verdict;
pub mod winsys;

pub use app::Core;
