//! Single-file backend detector entrypoint (`detect_text`), running
//! `platypus_core::checks::analyze_file`, optional `RulePack::check_text`,
//! deduplication, and `platypus-disable*` inline ignores.

use std::collections::HashSet;

use platypus_core::architecture::ArchitecturePolicy;
use platypus_core::checks::{analyze_file, rules_for_file};
use platypus_core::findings::Finding;
use platypus_core::inline_ignores::apply_inline_ignores;
use platypus_core::lang::ext_lower;
use platypus_core::rule_pack::RulePack;

use crate::profiler::{profile_findings, DetectorProfile, ProfileMeta};

/// Options for `detect_text`.
#[derive(Default)]
pub struct TextOptions<'a> {
    pub profile: Option<&'a DetectorProfile>,
    pub architecture: Option<&'a ArchitecturePolicy>,
    /// `false` disables `platypus-disable*` inline waivers.
    pub inline_ignores: bool,
    /// An installed rule pack's text hook; `None` runs the built-ins only.
    pub rule_pack: Option<&'static dyn RulePack>,
}

pub fn ext_from_file_path(file_path: &str) -> String {
    ext_lower(file_path)
}

/// Every built-in rule id [`detect_text`] can report for `file_path` under `arch`.
pub fn backend_engine_rule_ids(
    file_path: &str,
    arch: Option<&ArchitecturePolicy>,
) -> Vec<&'static str> {
    rules_for_file(file_path, arch)
}

/// Run the built-in backend detector plus any installed rule pack on `content`.
pub fn detect_text(content: &str, file_path: &str, options: &TextOptions<'_>) -> Vec<Finding> {
    let mut findings = profile_findings(
        options.profile,
        ProfileMeta {
            engine: "backend",
            phase: "analyze_file",
            rule_id: "all",
            target: file_path,
        },
        |f: &Finding| f.antipattern.as_str(),
        || analyze_file(content, file_path, options.architecture),
    );

    if let Some(pack) = options.rule_pack {
        let ext = ext_from_file_path(file_path);
        findings.extend(pack.check_text(content, file_path, &ext));
    }

    // Deduplicate identical findings on the same rule/line/snippet.
    let mut seen: HashSet<(String, i64, String)> = HashSet::new();
    findings.retain(|f| {
        let line_key = if f.line.is_finite() {
            f.line as i64
        } else {
            0
        };
        seen.insert((f.antipattern.clone(), line_key, f.snippet.clone()))
    });

    if options.inline_ignores {
        apply_inline_ignores(findings, Some(content))
    } else {
        findings
    }
}
