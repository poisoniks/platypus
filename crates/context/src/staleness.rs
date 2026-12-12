//! Tier 1 artifact staleness and drift checks (fast, run on `platypus context`
//! and as the baseline of `platypus doctor`).

use crate::artifact_schema::*;
use crate::context::{extract_section_value, extract_topology, BriefSummary, Ctx, TargetCandidate};
use crate::jsp;
use crate::util::{exists, js_trim, mtime_ms, read_json};
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{Map, Value};

#[derive(Debug, Clone, serde::Serialize, PartialEq)]
pub struct Finding {
    pub id: String,
    pub artifact: String,
    pub path: Option<String>,
    pub severity: &'static str,
    pub summary: String,
    pub fix: String,
}

impl Finding {
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), Value::String(self.id.clone()));
        m.insert("artifact".into(), Value::String(self.artifact.clone()));
        m.insert("path".into(), self.path.clone().map(Value::String).unwrap_or(Value::Null));
        m.insert("severity".into(), Value::String(self.severity.to_string()));
        m.insert("summary".into(), Value::String(self.summary.clone()));
        m.insert("fix".into(), Value::String(self.fix.clone()));
        Value::Object(m)
    }
}

pub fn finding(id: &str, artifact: &str, path: Option<String>, severity: &'static str, summary: String, fix: String) -> Finding {
    Finding { id: id.to_string(), artifact: artifact.to_string(), path, severity, summary, fix }
}

const KNOWN_CONFIG_KEYS: [&str; 8] = [
    "hook",
    "detector",
    "updateCheck",
    "stalenessCheck",
    "projectRoots",
    "reports",
    "$schema",
    "version",
];
const KNOWN_DETECTOR_KEYS: [&str; 5] = [
    "ignoreRules",
    "ignoreFiles",
    "ignoreValues",
    "architecture",
    "extensions",
];

pub fn architecture_sidecar_candidates_for(project_root: &str, context_dir: Option<&str>) -> Vec<String> {
    let mut c = vec![
        jsp::join(&[project_root, ".platypus", "architecture.json"]),
        jsp::join(&[project_root, "ARCHITECTURE.json"]),
    ];
    let ctx_legacy = jsp::join(&[context_dir.unwrap_or(project_root), "ARCHITECTURE.json"]);
    if !c.contains(&ctx_legacy) {
        c.push(ctx_legacy);
    }
    c
}

fn has_section(markdown: &str, heading: &str) -> bool {
    Regex::new(&format!(r"(?im)^##\s+{}\s*(?::.*)?$", regex::escape(heading)))
        .map(|r| r.is_match(markdown))
        .unwrap_or(false)
}

pub fn to_relative(file_path: Option<&str>, root: &str) -> Option<String> {
    let fp = file_path?;
    let rel = jsp::relative("/", root, fp);
    if !rel.is_empty() && !rel.starts_with("..") && !jsp::is_absolute(&rel) {
        Some(jsp::to_posix(&rel))
    } else {
        Some(fp.to_string())
    }
}

fn wrap_ticks(items: &[String]) -> String {
    items.iter().map(|k| format!("`{}`", k)).collect::<Vec<_>>().join(", ")
}

/// Check `SYSTEM.md` schema stamp, canonical sections, and `## Topology`.
pub fn check_system(system: Option<&str>, system_path: &str) -> Vec<Finding> {
    let Some(system) = system.filter(|p| !p.is_empty()) else { return vec![] };
    let mut out = Vec::new();
    let stamped = read_system_schema_version(system);
    if stamped.is_none() && !SYSTEM_CANONICAL_SECTIONS.iter().any(|s| has_section(system, s)) {
        out.push(finding(
            "system-schema-legacy",
            "SYSTEM.md",
            Some(system_path.to_string()),
            "route",
            format!(
                "SYSTEM.md has no schema stamp and none of the canonical sections ({}), so it does not match the current system record.",
                SYSTEM_CANONICAL_SECTIONS.join(", ")
            ),
            "Offer `init`, which preserves confirmed answers and fills the gaps by interview. Do not rewrite the file from inference.".to_string(),
        ));
    } else if let Some(v) = stamped {
        if v < SYSTEM_SCHEMA_VERSION {
            out.push(finding(
                "system-schema-outdated",
                "SYSTEM.md",
                Some(system_path.to_string()),
                "route",
                format!("SYSTEM.md is stamped system-schema {}; the current record is {}.", v, SYSTEM_SCHEMA_VERSION),
                "Offer `init` to bring the record current, preserving confirmed answers.".to_string(),
            ));
        }
    }
    if let Some(raw_topo) = extract_section_value(Some(system), "Topology") {
        if !raw_topo.is_empty() && extract_topology(Some(system)).is_none() {
            out.push(finding(
                "system-invalid-topology",
                "SYSTEM.md",
                Some(system_path.to_string()),
                "mention",
                format!(
                    "SYSTEM.md declares `## Topology` as `{}` which is not a recognized topology. Valid values are {}.",
                    raw_topo,
                    VALID_TOPOLOGIES.iter().map(|v| format!("`{v}`")).collect::<Vec<_>>().join(", ")
                ),
                "Update `## Topology` in SYSTEM.md to one of the recognized topologies.".to_string(),
            ));
        }
    }
    out
}

pub fn js_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Check `.platypus/architecture.json` sidecar location, schemaVersion, and freshness.
pub fn check_architecture_sidecar(arch_path: Option<&str>, sidecar_candidates: &[String], project_root: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let canonical = sidecar_candidates.first();
    let Some(present) = sidecar_candidates.iter().find(|c| exists(c)) else { return out };
    let rel_present = to_relative(Some(present), project_root).unwrap();
    if let Some(canon) = canonical {
        if jsp::resolve(present, &[]) != jsp::resolve(canon, &[]) {
            out.push(finding(
                "architecture-sidecar-legacy-path",
                "architecture.json",
                Some(rel_present.clone()),
                "auto",
                format!("The architecture sidecar sits at {}, a location kept only for backward compatibility.", rel_present),
                format!(
                    "Move it to {} the next time the sidecar is written. No user decision is needed.",
                    to_relative(Some(canon), project_root).unwrap()
                ),
            ));
        }
    }
    let sidecar = read_json(present);
    let schema_version = read_sidecar_schema_version(sidecar.as_ref());
    if let Some(sc) = &sidecar {
        if js_truthy(sc) && (schema_version.is_none() || schema_version.unwrap() < ARCHITECTURE_SIDECAR_SCHEMA_VERSION) {
            out.push(finding(
                "architecture-sidecar-schema-outdated",
                "architecture.json",
                Some(rel_present.clone()),
                "route",
                format!(
                    "{} is schemaVersion {}; the current sidecar is {}. Normative conventions moved to ARCHITECTURE.md frontmatter.",
                    rel_present,
                    schema_version.map(|v| v.to_string()).unwrap_or_else(|| "unset".to_string()),
                    ARCHITECTURE_SIDECAR_SCHEMA_VERSION
                ),
                "Offer `document` to regenerate the sidecar. It reads the existing ARCHITECTURE.md and codebase, so no interview is needed.".to_string(),
            ));
        }
    }
    if let Some(ap) = arch_path {
        let am = mtime_ms(ap);
        let sm = mtime_ms(present);
        if let (Some(a), Some(s)) = (am, sm) {
            if a > s {
                out.push(finding(
                    "architecture-sidecar-stale",
                    "architecture.json",
                    Some(rel_present.clone()),
                    "mention",
                    format!(
                        "ARCHITECTURE.md was edited after {} was generated, so the sidecar's containers, contracts, and ADR index may contradict it.",
                        rel_present
                    ),
                    "Offer `document` to refresh the sidecar, preserving ARCHITECTURE.md.".to_string(),
                ));
            }
        }
    }
    out
}

pub fn unique_roots(a: &str, b: Option<&str>) -> Vec<String> {
    let mut roots = vec![jsp::resolve(a, &[])];
    if let Some(b) = b {
        if !b.is_empty() {
            let r = jsp::resolve(b, &[]);
            if !roots.contains(&r) {
                roots.push(r);
            }
        }
    }
    roots
}

pub fn check_config(project_root: &str, repo_root: Option<&str>) -> Vec<Finding> {
    let mut out = Vec::new();
    for root in unique_roots(project_root, repo_root) {
        for name in ["config.json", "config.local.json"] {
            let fp = jsp::join(&[&root, ".platypus", name]);
            let Some(raw) = read_json(&fp) else { continue };
            let Some(obj) = raw.as_object() else { continue };
            let rel = to_relative(Some(&fp), if project_root.is_empty() { &root } else { project_root }).unwrap();
            let unknown: Vec<String> = obj.keys().filter(|k| !KNOWN_CONFIG_KEYS.contains(&k.as_str())).cloned().collect();
            if !unknown.is_empty() {
                out.push(finding(
                    "config-unknown-keys",
                    "config.json",
                    Some(rel.clone()),
                    "mention",
                    format!(
                        "{} has top-level key(s) nothing reads: {}. Recognized keys are {}.",
                        rel,
                        wrap_ticks(&unknown),
                        wrap_ticks(&KNOWN_CONFIG_KEYS.iter().map(|s| s.to_string()).collect::<Vec<_>>())
                    ),
                    "Report the exact keys to the user. A near-miss of a real key is a setting that has never applied.".to_string(),
                ));
            }
            if let Some(det) = obj.get("detector").and_then(|d| d.as_object()) {
                let unknown_d: Vec<String> = det.keys().filter(|k| !KNOWN_DETECTOR_KEYS.contains(&k.as_str())).cloned().collect();
                if !unknown_d.is_empty() {
                    out.push(finding(
                        "config-unknown-detector-keys",
                        "config.json",
                        Some(rel.clone()),
                        "mention",
                        format!(
                            "{} has `detector` key(s) nothing reads: {}. Recognized keys are {}.",
                            rel,
                            wrap_ticks(&unknown_d),
                            wrap_ticks(&KNOWN_DETECTOR_KEYS.iter().map(|s| s.to_string()).collect::<Vec<_>>())
                        ),
                        "Report the exact keys. `ignoreRule` for `ignoreRules` (or `designSystem` for `architecture`) is a common mismatch and has no effect.".to_string(),
                    ));
                }
            }
        }
    }
    out
}

pub fn js_json_stringify(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "null".into())
}

pub fn check_service_briefs(candidates: &[BriefSummary], project_root: &str) -> Vec<Finding> {
    if project_root.is_empty() {
        return vec![];
    }
    let mut orphaned: Vec<&BriefSummary> = Vec::new();
    for b in candidates {
        let Some(t) = b.primary_target.as_deref() else { continue };
        if t.is_empty() {
            continue;
        }
        let lower = t.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") || t.starts_with("route:") {
            continue;
        }
        if !exists(&jsp::join(&[project_root, t])) {
            orphaned.push(b);
        }
    }
    if orphaned.is_empty() {
        return vec![];
    }
    let paths: Vec<String> = orphaned.iter().map(|b| b.path.clone()).filter(|p| !p.is_empty()).collect();
    vec![finding(
        "service-brief-orphaned",
        "service brief",
        if paths.is_empty() { None } else { Some(paths.join(", ")) },
        "mention",
        format!(
            "{} persisted service brief(s) name a primary target that no longer exists: {}.",
            orphaned.len(),
            orphaned
                .iter()
                .map(|b| format!("{} → {}", b.path, b.primary_target.as_deref().unwrap_or("")))
                .collect::<Vec<_>>()
                .join("; ")
        ),
        "Ask whether the service module moved (repoint the brief) or was removed (delete the brief). Until then the brief is authority for a file that is gone.".to_string(),
    )]
}

pub fn check_project_roots(patterns: &[String], candidates_len: usize) -> Vec<Finding> {
    let positive: Vec<&String> = patterns.iter().filter(|p| !p.is_empty() && !js_trim(p).starts_with('!')).collect();
    if positive.is_empty() || candidates_len > 0 {
        return vec![];
    }
    vec![finding(
        "config-project-roots-match-nothing",
        "config.json",
        Some(".platypus/config.json".to_string()),
        "mention",
        format!(
            "`projectRoots` declares {}, but no directory matches any of them, so the repo root is being treated as the active project.",
            positive.iter().map(|p| format!("`{}`", p)).collect::<Vec<_>>().join(", ")
        ),
        "Report the patterns and ask which directories they should name. A renamed workspace folder is the usual cause.".to_string(),
    )]
}

pub struct BootExtras {
    pub abs_architecture_path: Option<String>,
    pub sidecar_candidates: Vec<String>,
    pub project_root_patterns: Option<Vec<String>>,
    pub target_candidates: Vec<TargetCandidate>,
}

pub struct BootFindingGroups {
    pub system: Vec<Finding>,
    pub architecture_sidecar: Vec<Finding>,
    pub architecture_drift: Vec<Finding>,
    pub config: Vec<Finding>,
    pub service_briefs: Vec<Finding>,
    pub project_roots: Vec<Finding>,
}

pub fn collect_boot_finding_groups(ctx: &Ctx, cwd: &str, extras: &BootExtras) -> BootFindingGroups {
    let project_root = if ctx.project_root.is_empty() { cwd.to_string() } else { ctx.project_root.clone() };
    BootFindingGroups {
        system: check_system(ctx.system.as_deref(), ctx.system_path.as_deref().unwrap_or("SYSTEM.md")),
        architecture_sidecar: check_architecture_sidecar(
            extras.abs_architecture_path.as_deref(),
            &extras.sidecar_candidates,
            &project_root,
        ),
        architecture_drift: crate::staleness_deep::check_architecture_dead_paths(
            ctx.architecture.as_deref(),
            extras.abs_architecture_path.as_deref(),
            &project_root,
            Some(&ctx.repo_root),
        ),
        config: check_config(&project_root, Some(&ctx.repo_root)),
        service_briefs: check_service_briefs(&ctx.service_brief_candidates, &project_root),
        project_roots: match &extras.project_root_patterns {
            Some(patterns) => check_project_roots(patterns, extras.target_candidates.len()),
            None => Vec::new(),
        },
    }
}

pub fn collect_boot_findings(ctx: &Ctx, cwd: &str, extras: &BootExtras) -> Vec<Finding> {
    let groups = collect_boot_finding_groups(ctx, cwd, extras);
    let mut out = Vec::new();
    out.extend(groups.system);
    out.extend(groups.architecture_sidecar);
    out.extend(groups.architecture_drift);
    out.extend(groups.config);
    out.extend(groups.service_briefs);
    out.extend(groups.project_roots);
    out
}

pub static _UNUSED: Lazy<()> = Lazy::new(|| ());
