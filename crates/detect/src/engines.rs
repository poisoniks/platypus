//! Scan options and error type for `platypus detect`.

use std::rc::Rc;

use platypus_core::architecture::ArchitecturePolicy;
use platypus_core::rule_pack::RulePack;

use crate::profiler::DetectorProfile;

/// The per-target scan options `detect_cli` builds.
#[derive(Clone, Default)]
pub struct ScanOptions {
    /// False under `--no-config` / `--no-inline-ignores`.
    pub inline_ignores: bool,
    /// Loaded `ARCHITECTURE.md` policy when enabled and present.
    pub architecture: Option<Rc<ArchitecturePolicy>>,
    /// Optional profiling collector (library callers only; no CLI flag).
    pub profile: Option<Rc<DetectorProfile>>,
    /// Installed rule pack (`platypus_core::rule_pack`), passed through to `detect_text`.
    pub rule_pack: Option<&'static dyn RulePack>,
}

/// An error raised while scanning a target.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineError {
    pub message: String,
}

impl EngineError {
    pub fn new(message: impl Into<String>) -> Self {
        EngineError {
            message: message.into(),
        }
    }
}
