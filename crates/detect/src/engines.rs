//! Scan options and error type for `impeccable detect`.

use std::rc::Rc;

use impeccable_core::rule_pack::RulePack;

use crate::design_system::DesignSystem;
use crate::profiler::DetectorProfile;

/// The per-target scan options `detectCli` builds.
#[derive(Clone, Default)]
pub struct ScanOptions {
    /// JS `options.inlineIgnores` (false under `--no-config` / `--no-inline-ignores`).
    pub inline_ignores: bool,
    /// JS `options.designSystem` (only when a DESIGN.md governs the target).
    pub design_system: Option<Rc<DesignSystem>>,
    /// JS `options.profile` (library callers only; no CLI flag).
    pub profile: Option<Rc<DetectorProfile>>,
    /// The installed rule pack (`impeccable_core::rule_pack`), passed through
    /// to the text engine. `None` in the `impeccable` binary, which ships the
    /// built-in rules only.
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
