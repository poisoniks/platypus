//! platypus-core: the rule logic of the platypus detector engine.
//!
//! Everything the rules are written against lives in `platypus-foundation`.
//! This crate re-exports those modules so consumers can name everything through
//! `platypus_core::`. No filesystem, process, or network access lives here.

pub mod checks;

pub use platypus_foundation::{
    color, constants, fdlibm_trig, findings, fonts, inline_ignores, js, js_ext_a, js_ext_b, page,
    registry, rule_pack,
};
