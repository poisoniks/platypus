//! platypus-foundation: the helper layer of the platypus engine. It carries
//! the JS runtime semantics the engine depends on (number and string
//! formatting), the rule registry, inline-ignore handling, the plain-data
//! `ArchitecturePolicy`, finding types, and the `RulePack` extension trait.
//!
//! What is NOT here is the rule logic: the AST/lexical analyzers and their
//! heuristics live in `platypus-core`.

pub mod architecture;
pub mod findings;
pub mod inline_ignores;
pub mod js;
pub mod js_ext_a;
pub mod js_ext_b;
pub mod registry;
pub mod rule_pack;
