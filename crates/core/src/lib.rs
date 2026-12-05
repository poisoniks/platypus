//! impeccable-core: the rule logic of the impeccable detector engine.
//!
//! Everything the rules are written against lives in `impeccable-foundation`.
//! This crate re-exports those modules so consumers can name everything through
//! `impeccable_core::`. No filesystem, process, or network access lives here.

pub mod checks;

pub use impeccable_foundation::{
    color, constants, fdlibm_trig, findings, fonts, inline_ignores, js, js_ext_a, js_ext_b, page,
    registry, rule_pack,
};
