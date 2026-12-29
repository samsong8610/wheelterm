//! Operability helpers (logs folder, diagnostics bundle, runtime health).

#![cfg_attr(not(feature = "gui"), allow(dead_code, unused_imports))]

pub mod diagnostics;
#[cfg_attr(not(feature = "gui"), allow(dead_code))]
mod open_logs;
#[cfg_attr(not(feature = "gui"), allow(dead_code))]
mod runtime_health;

pub use diagnostics::{
    bundle_entry_allowed, diagnostics_zip_name, export_diagnostics_bundle, DIAGNOSTICS_LOG_DAYS,
};
pub use open_logs::spawn_open_logs_folder;
pub use runtime_health::{RuntimeHealthInputs, RuntimeHealthSnapshot, TunnelTrafficTotals};
