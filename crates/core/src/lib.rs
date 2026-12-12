//! platypus-core: the backend static analysis rule engine.
//!
//! Everything the rules are written against lives in `platypus-foundation`.
//! This crate re-exports those modules so consumers can name everything through
//! `platypus_core::`. No filesystem, process, or network access lives here.

pub mod ast;
pub mod checks;
pub mod lang;

pub use platypus_foundation::{
    architecture, findings, inline_ignores, js, js_ext_a, js_ext_b, registry, rule_pack,
};
