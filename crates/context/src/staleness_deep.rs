//! Tier 2 deep drift checks (doctor only): dead paths, frontmatter enum
//! validation, SYSTEM.md vs ARCHITECTURE.md topology agreement, layers.order
//! directory verification, section coverage, detector ignores, hook wiring,
//! and monorepo workspace checks.

use crate::architecture_map::{is_relative_path, path_mentions};
use crate::architecture_parser::{parse_architecture_md, REQUIRED_COVERAGE_SECTIONS};
use crate::artifact_schema::{
    VALID_API_ERROR_ENVELOPES, VALID_API_PAGINATION, VALID_API_STYLES, VALID_API_VERSIONING,
    VALID_DATA_ID_FORMATS, VALID_DATA_MIGRATIONS, VALID_TOPOLOGIES,
};
use crate::context::{extract_topology, TargetCandidate};
use crate::jsp;
use crate::staleness::{finding, js_truthy, to_relative, unique_roots, Finding};
use crate::util::{exists, js_trim, read_json, safe_read};
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{Map, Value};

const NAMED: usize = 5;

fn named_files(arch: &str, arch_path: &str, repo_root: Option<&str>) -> (Vec<(String, std::path::PathBuf)>, Vec<String>) {
    let mut bases: Vec<std::path::PathBuf> = vec![std::path::Path::new(arch_path).parent().map(std::path::Path::to_path_buf).unwrap_or_default()];
    if let Some(r) = repo_root.filter(|r| !r.is_empty()).map(std::path::PathBuf::from) {
        if r != bases[0] {
            bases.push(r);
        }
    }
    let mut named: Vec<String> = Vec::new();
    for line in arch.lines() {
        for p in path_mentions(line) {
            let p = p.split(['#', '?']).next().unwrap_or_default().to_string();
            if p.contains('/') && is_relative_path(&p) && !p.starts_with('@') && !p.contains(['*', '{', '}']) && !named.contains(&p) {
                named.push(p);
            }
        }
    }
    let (mut live, mut dead) = (Vec::new(), Vec::new());
    for p in named {
        if let Some(found) = bases.iter().map(|b| b.join(&p)).find(|f| f.exists()) {
            live.push((p, found));
            continue;
        }
        let last = p.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        let has_ext = last.rsplit_once('.').is_some_and(|(_, e)| e.starts_with(|c: char| c.is_ascii_alphabetic()));
        let first = p.split('/').next().unwrap_or_default();
        if has_ext || bases.iter().any(|b| b.join(first).exists()) {
            dead.push(p);
        }
    }
    (live, dead)
}

/// Files `ARCHITECTURE.md` names that no longer exist.
pub fn check_architecture_dead_paths(arch: Option<&str>, arch_path: Option<&str>, project_root: &str, repo_root: Option<&str>) -> Vec<Finding> {
    let (Some(arch), Some(arch_path)) = (arch, arch_path) else { return vec![] };
    if project_root.is_empty() {
        return vec![];
    }
    let rel_arch = to_relative(Some(arch_path), project_root).unwrap_or_else(|| "ARCHITECTURE.md".to_string());
    let (_, dead) = named_files(arch, arch_path, repo_root);
    if dead.is_empty() {
        return vec![];
    }
    vec![finding(
        "architecture-md-dead-path",
        "ARCHITECTURE.md",
        Some(rel_arch.clone()),
        "route",
        format!("{} names {} that no longer {}: {}.", rel_arch, if dead.len() == 1 { "a file" } else { "files" }, if dead.len() == 1 { "exists" } else { "exist" }, listed(&dead)),
        "Point each line at where its file lives now, or drop it. `document` regenerates ARCHITECTURE.md from the code.".to_string(),
    )]
}

/// Frontmatter enum validation, `SYSTEM.md` vs `ARCHITECTURE.md` topology agreement,
/// and `layers.order` directory verification.
pub fn check_architecture_drift(
    arch: Option<&str>,
    arch_path: Option<&str>,
    system: Option<&str>,
    project_root: &str,
    repo_root: Option<&str>,
) -> Vec<Finding> {
    let (Some(arch), Some(arch_path)) = (arch, arch_path) else { return vec![] };
    if project_root.is_empty() {
        return vec![];
    }
    let rel_arch = to_relative(Some(arch_path), project_root).unwrap_or_else(|| "ARCHITECTURE.md".to_string());
    let fm = parse_architecture_md(arch).frontmatter.unwrap_or_default();
    let mut out = Vec::new();

    // 1. Validate frontmatter enum fields
    let mut invalid_enums: Vec<String> = Vec::new();
    let mut check_enum = |path: &str, val: Option<&Value>, allowed: &[&str]| {
        let Some(s) = val.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return };
        if !allowed.contains(&s.to_ascii_lowercase().as_str()) {
            invalid_enums.push(format!("{path}={s} (expected {})", allowed.join("|")));
        }
    };
    check_enum("topology", fm.get("topology"), &VALID_TOPOLOGIES);
    if let Some(api) = fm.get("api") {
        check_enum("api.style", api.get("style"), &VALID_API_STYLES);
        check_enum("api.versioning", api.get("versioning"), &VALID_API_VERSIONING);
        check_enum("api.pagination", api.get("pagination"), &VALID_API_PAGINATION);
        check_enum("api.errorEnvelope", api.get("errorEnvelope"), &VALID_API_ERROR_ENVELOPES);
    }
    if let Some(data) = fm.get("data") {
        check_enum("data.idFormat", data.get("idFormat"), &VALID_DATA_ID_FORMATS);
        check_enum("data.migrations", data.get("migrations"), &VALID_DATA_MIGRATIONS);
    }
    if !invalid_enums.is_empty() {
        out.push(finding(
            "architecture-frontmatter-invalid",
            "ARCHITECTURE.md",
            Some(rel_arch.clone()),
            "mention",
            format!("{} declares unrecognized frontmatter enum value(s): {}.", rel_arch, listed(&invalid_enums)),
            "Update the frontmatter field(s) to match the normative Spec 4.1 enum values.".to_string(),
        ));
    }

    // 2. SYSTEM.md vs ARCHITECTURE.md topology agreement
    if let (Some(sys_topo), Some(arch_topo)) = (
        extract_topology(system),
        fm.get("topology").and_then(Value::as_str).map(|s| s.trim().to_ascii_lowercase()).filter(|s| VALID_TOPOLOGIES.contains(&s.as_str())),
    ) {
        if sys_topo != arch_topo {
            out.push(finding(
                "architecture-topology-mismatch",
                "ARCHITECTURE.md",
                Some(rel_arch.clone()),
                "route",
                format!("SYSTEM.md declares topology `{sys_topo}`, but {rel_arch} frontmatter declares `{arch_topo}`."),
                "Align `topology` across SYSTEM.md and ARCHITECTURE.md (or run `document` after updating SYSTEM.md).".to_string(),
            ));
        }
    }

    // 3. layers.order directory verification (when project has source dirs)
    if let Some(order) = fm.get("layers").and_then(|l| l.get("order")).and_then(Value::as_array) {
        let layers: Vec<String> = order
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if !layers.is_empty() {
            let mut search_bases = vec![std::path::PathBuf::from(project_root)];
            if let Some(rr) = repo_root.filter(|r| !r.is_empty()) {
                let p = std::path::PathBuf::from(rr);
                if !search_bases.contains(&p) {
                    search_bases.push(p);
                }
            }
            let source_roots = ["src", "app", "server", "api", "backend", "services", "lib"];
            let populated_src_dirs: Vec<std::path::PathBuf> = search_bases
                .iter()
                .flat_map(|b| source_roots.iter().map(move |s| b.join(s)))
                .filter(|d| d.is_dir())
                .collect();
            if !populated_src_dirs.is_empty() {
                let layer_exists = |layer: &str| {
                    search_bases.iter().any(|b| b.join(layer).is_dir())
                        || populated_src_dirs.iter().any(|d| d.join(layer).is_dir())
                };
                let (present, missing): (Vec<String>, Vec<String>) = layers.into_iter().partition(|l| layer_exists(l));
                if !missing.is_empty() {
                    let msg = if present.is_empty() {
                        format!(
                            "{rel_arch} declares `layers.order` ({}), but none of those directories exist under the source tree.",
                            listed(&missing)
                        )
                    } else {
                        format!(
                            "{rel_arch} declares `layers.order`, but layer director{} {} could not be found (while {} exist).",
                            if missing.len() == 1 { "y" } else { "ies" },
                            listed(&missing),
                            listed(&present)
                        )
                    };
                    out.push(finding(
                        "architecture-layers-missing",
                        "ARCHITECTURE.md",
                        Some(rel_arch),
                        "mention",
                        msg,
                        "Update `layers.order` in ARCHITECTURE.md frontmatter to match the repository's real directory names, or create the missing layer modules.".to_string(),
                    ));
                }
            }
        }
    }

    out
}

fn listed(names: &[String]) -> String {
    let shown: Vec<String> = names.iter().take(NAMED).map(|n| format!("`{n}`")).collect();
    let more = names.len().saturating_sub(NAMED);
    if more > 0 { format!("{} and {} more", shown.join(", "), more) } else { shown.join(", ") }
}

fn has_coverage_value(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Array(a)) => a.iter().any(|x| has_coverage_value(Some(x))),
        Some(Value::Object(o)) => o.values().any(|x| has_coverage_value(Some(x))),
        Some(Value::String(s)) => {
            let t = js_trim(s);
            if t.is_empty() {
                return false;
            }
            let inner_empty = |open: char, close: char| -> bool {
                t.starts_with(open) && t.ends_with(close) && t.len() >= 2 && t[1..t.len() - 1].chars().all(|c| c.is_whitespace())
            };
            !(inner_empty('[', ']') || inner_empty('{', '}'))
        }
        _ => false,
    }
}

/// Check that `ARCHITECTURE.md` covers the three normative structural pillars.
pub fn check_architecture_coverage(arch: Option<&str>, arch_path: Option<&str>) -> Vec<Finding> {
    let Some(arch) = arch.filter(|d| !d.is_empty()) else { return vec![] };
    let model = parse_architecture_md(arch);
    let missing: Vec<&str> = REQUIRED_COVERAGE_SECTIONS
        .iter()
        .filter(|(section, fm_key)| {
            let has_sec = model.has_section(section);
            let has_fm = fm_key.is_some_and(|k| has_coverage_value(model.frontmatter.as_ref().and_then(|f| f.get(k))));
            !has_sec && !has_fm
        })
        .map(|(section, _)| *section)
        .collect();
    if missing.is_empty() {
        return vec![];
    }
    vec![finding(
        "architecture-md-coverage",
        "ARCHITECTURE.md",
        arch_path.map(|s| s.to_string()),
        "mention",
        format!(
            "{} is missing normative section(s): {}. Agents implementing or reviewing backend modules get no architectural boundaries for those areas.",
            arch_path.filter(|p| !p.is_empty()).unwrap_or("ARCHITECTURE.md"),
            missing.join(", ")
        ),
        "Run `document` to populate missing sections from the codebase, or document those boundaries directly.".to_string(),
    )]
}

fn wrap_ticks(items: &[String]) -> String {
    items.iter().map(|k| format!("`{}`", k)).collect::<Vec<_>>().join(", ")
}

fn js_string(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::String(s) => s.clone(),
        other => crate::critique_storage::js_string_value(other),
    }
}

pub fn check_detector_ignores(project_root: &str, known_rule_ids: Option<&[String]>) -> Vec<Finding> {
    let mut out = Vec::new();
    if project_root.is_empty() {
        return out;
    }
    for name in ["config.json", "config.local.json"] {
        let fp = jsp::join(&[project_root, ".platypus", name]);
        let Some(raw) = read_json(&fp) else { continue };
        let Some(detector) = raw.get("detector") else { continue };
        if !js_truthy(detector) || !(detector.is_object() || detector.is_array()) {
            continue;
        }
        let rel = to_relative(Some(&fp), project_root).unwrap();
        if let (Some(known), Some(rules)) = (known_rule_ids, detector.get("ignoreRules").and_then(|v| v.as_array())) {
            let unknown: Vec<String> = rules
                .iter()
                .map(|r| js_trim(&js_string_or_empty(r)).to_lowercase())
                .filter(|r| !r.is_empty() && r != "*" && !known.contains(r))
                .collect();
            if !unknown.is_empty() {
                out.push(finding(
                    "detector-ignore-rules-unknown",
                    "config.json",
                    Some(rel.clone()),
                    "mention",
                    format!(
                        "{} ignores rule id(s) the detector does not have: {}. Either the rule was renamed or removed, or the id was mistyped and has never suppressed anything.",
                        rel,
                        wrap_ticks(&unknown)
                    ),
                    "Report the exact ids. Removing them is safe; keeping a dead ignore hides that the rule is gone.".to_string(),
                ));
            }
        }
        if let Some(files) = detector.get("ignoreFiles").and_then(|v| v.as_array()) {
            let missing: Vec<String> = files
                .iter()
                .map(|e| js_trim(&js_string_or_empty(e)).to_string())
                .filter(|e| !e.is_empty() && !e.contains('*') && !exists(&jsp::join(&[project_root, e])))
                .collect();
            if !missing.is_empty() {
                out.push(finding(
                    "detector-ignore-files-missing",
                    "config.json",
                    Some(rel.clone()),
                    "mention",
                    format!("{} ignores file path(s) that no longer exist: {}.", rel, wrap_ticks(&missing)),
                    "Ask whether the file moved (repoint the entry) or was deleted (drop it). A stale entry silently stops covering the file that replaced it.".to_string(),
                ));
            }
        }
    }
    out
}

fn js_string_or_empty(v: &Value) -> String {
    if js_truthy(v) {
        js_string(v)
    } else {
        String::new()
    }
}

fn collect_hook_commands(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => {
            if crate::hook_markers::is_design_hook_command(s) {
                out.push(s.clone());
            }
        }
        Value::Array(a) => {
            for e in a {
                collect_hook_commands(e, out);
            }
        }
        Value::Object(o) => {
            for e in o.values() {
                collect_hook_commands(e, out);
            }
        }
        _ => {}
    }
}

static PLACEHOLDER: Lazy<Regex> = Lazy::new(|| Regex::new(r"\$\{[^}]*\}|\$[A-Za-z_]").unwrap());

fn hook_script_token_from(command: &str) -> Option<String> {
    crate::hook_markers::hook_program_token(command)
}

fn resolve_hook_script_path(token: &str, root: &str) -> Option<String> {
    if token.is_empty() {
        return None;
    }
    if token.contains("$(") || token.contains('`') {
        return None;
    }
    let expanded = token.replace("${CLAUDE_PROJECT_DIR}", root);
    if PLACEHOLDER.is_match(&expanded) {
        return None;
    }
    Some(if jsp::is_absolute(&expanded) { expanded } else { jsp::join(&[root, &expanded]) })
}

pub fn check_hook_installation(
    project_root: &str,
    repo_root: Option<&str>,
    provider_id: &str,
    user_manifest: Option<&str>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    let manifests = crate::context_cli::hook_manifests_for(provider_id);
    if manifests.is_empty() {
        return out;
    }
    let project_roots = unique_roots(project_root, repo_root);
    let mut entries: Vec<(&str, String, bool)> = Vec::new();
    for root in &project_roots {
        for rel in manifests {
            entries.push((root, jsp::join(&[root, rel]), false));
        }
    }
    if let Some(mp) = user_manifest {
        let mp = jsp::resolve(mp, &[]);
        if !entries.iter().any(|(_, existing, _)| *existing == mp) {
            entries.push((project_root, mp, true));
        }
    }
    let mut installed_at: Option<String> = None;
    for (root, mp, is_user) in &entries {
        let Some(raw) = read_json(mp) else { continue };
        let Some(hooks) = crate::hook_markers::active_manifest_hook_subtree(&raw) else { continue };
        if !js_truthy(&hooks) {
            continue;
        }
        let mut commands = Vec::new();
        collect_hook_commands(&hooks, &mut commands);
        if commands.is_empty() {
            continue;
        }
        let base = if project_root.is_empty() { *root } else { project_root };
        installed_at = to_relative(Some(mp), base);
        let broken: Vec<&String> = commands
            .iter()
            .filter(|c| {
                let Some(token) = hook_script_token_from(c) else { return false };
                let base = if provider_id == "antigravity" { jsp::dirname(mp) } else { root.to_string() };
                let Some(abs) = resolve_hook_script_path(&token, &base) else { return false };
                !exists(&abs)
            })
            .collect();
        if provider_id == "cursor" && crate::hook_markers::cursor_manifest_has_retired_gate(&raw) {
            let ia = installed_at.clone().unwrap();
            out.push(finding(
                "cursor-hook-pre-edit-gate",
                "hook manifest",
                Some(ia.clone()),
                "auto",
                format!(
                    "{} still runs the architecture hook as Cursor's `preToolUse` write gate, which is retired. Cursor now runs it after each edit on `postToolUse` and hands the findings to the agent as context.",
                    ia
                ),
                "Move the entry to `postToolUse`: `platypus doctor --fix`, `platypus hooks on`, or the next `platypus update` does it.".to_string(),
            ));
        }
        if !broken.is_empty() {
            let ia = installed_at.clone().unwrap();
            out.push(finding(
                "hook-script-missing",
                "hook manifest",
                Some(ia.clone()),
                "mention",
                format!(
                    "{} installs the architecture hook, but its script path does not exist: {}. The hook runs as a no-op, so backend edits have been going unscanned while the project looks covered.",
                    ia,
                    broken.iter().map(|c| format!("`{}`", c)).collect::<Vec<_>>().join(", ")
                ),
                if *is_user && matches!(provider_id, "claude-code" | "antigravity") {
                    "Reinstall with `platypus update --user`, which rewrites this user-level manifest against the skill's current location."
                } else if *is_user {
                    "Edit this user-level manifest by hand: point the command at the installed skill's launcher, or remove the Platypus entry. `platypus update --user` installs project hooks and does not repoint this file."
                } else {
                    "Reinstall with `platypus hooks on`, which rewrites the manifest against the skill's current location."
                }
                .to_string(),
            ));
        }
    }
    if let Some(ia) = installed_at {
        for root in &project_roots {
            for name in ["config.json", "config.local.json"] {
                let cp = jsp::join(&[root, ".platypus", name]);
                let Some(raw) = read_json(&cp) else { continue };
                let Some(hook) = raw.get("hook") else { continue };
                if js_truthy(hook) && hook.get("enabled") == Some(&Value::Bool(false)) {
                    let base = if project_root.is_empty() { root.as_str() } else { project_root };
                    out.push(finding(
                        "hook-enabled-conflict",
                        "config.json",
                        to_relative(Some(&cp), base),
                        "mention",
                        format!(
                            "{} installs the architecture hook while this config sets `hook.enabled: false`, so the hook fires and then declines to scan.",
                            ia
                        ),
                        "Ask which was intended: `platypus hooks on` to enable, or `platypus hooks off` to uninstall the manifest entry as well.".to_string(),
                    ));
                    return out;
                }
            }
        }
    }
    out
}

pub struct WorkspaceRow {
    pub name: String,
    pub path: String,
    pub system_status: &'static str,
    pub system_path: Option<String>,
    pub architecture_status: &'static str,
    pub architecture_path: Option<String>,
    pub topology: Option<String>,
}

impl WorkspaceRow {
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), Value::String(self.name.clone()));
        m.insert("path".into(), Value::String(self.path.clone()));
        m.insert("systemStatus".into(), Value::String(self.system_status.to_string()));
        m.insert("systemPath".into(), self.system_path.clone().map(Value::String).unwrap_or(Value::Null));
        m.insert("architectureStatus".into(), Value::String(self.architecture_status.to_string()));
        m.insert("architecturePath".into(), self.architecture_path.clone().map(Value::String).unwrap_or(Value::Null));
        m.insert("topology".into(), self.topology.clone().map(Value::String).unwrap_or(Value::Null));
        Value::Object(m)
    }
}

pub fn check_workspaces(repo_root: &str, candidates: &[TargetCandidate]) -> (Vec<Finding>, Vec<WorkspaceRow>) {
    if repo_root.is_empty() || candidates.is_empty() {
        return (vec![], vec![]);
    }
    let mut findings = Vec::new();
    let mut workspaces = Vec::new();
    for c in candidates {
        let system_path = c.system_path.as_deref().map(|p| jsp::join(&[repo_root, p]));
        let system = system_path.as_deref().and_then(safe_read);
        let topology = extract_topology(system.as_deref());
        workspaces.push(WorkspaceRow {
            name: c.name.clone(),
            path: c.path.clone(),
            system_status: c.system_status,
            system_path: c.system_path.clone(),
            architecture_status: c.architecture_status,
            architecture_path: c.architecture_path.clone(),
            topology,
        });
    }
    let inherited: Vec<&WorkspaceRow> = workspaces.iter().filter(|w| w.system_status == "inherited").collect();
    if !inherited.is_empty() {
        findings.push(finding(
            "workspace-context-inherited",
            "SYSTEM.md",
            None,
            "mention",
            format!(
                "{} of {} workspace(s) inherit the repo-root SYSTEM.md: {}. Inheritance is intended; whether one record truthfully describes these services is not something this check can tell.",
                inherited.len(),
                workspaces.len(),
                inherited.iter().map(|w| format!("`{}`", w.path)).collect::<Vec<_>>().join(", ")
            ),
            "Ask the user whether the inherited record describes each service. Where it does not, `init` in that workspace writes a child SYSTEM.md that overrides it.".to_string(),
        ));
    }
    (findings, workspaces)
}

pub fn load_known_rule_ids() -> Option<Vec<String>> {
    Some(platypus_core::registry::ANTIPATTERNS.iter().map(|r| r.id.to_lowercase()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    static TMP_SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    fn tmp() -> String {
        let base = std::env::temp_dir().join(format!(
            "platypus-doctor-arch-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
            TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&base).unwrap();
        let real = std::fs::canonicalize(&base).unwrap().to_string_lossy().into_owned();
        real.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(real)
    }

    fn write(root: &str, rel: &str, body: &str) {
        let p = std::path::Path::new(root).join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    #[test]
    fn architecture_drift_catches_dead_paths_invalid_enums_topology_mismatch_and_missing_layers() {
        let root = tmp();
        write(&root, "src/domain/order.ts", "export {};\n");
        write(&root, "src/transport/routes.ts", "export {};\n");
        let system = "# System\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\nmonolith\n";
        let arch = "---\ntopology: microservices\napi:\n  style: soap\n  errorEnvelope: rfc9457\ndata:\n  migrations: prisma\nlayers:\n  order: [domain, application, transport]\n---\n\n# Arch\n\nSee `src/domain/order.ts` and `src/missing/handler.ts`.\n";
        let arch_path = format!("{root}/ARCHITECTURE.md");

        let dead = check_architecture_dead_paths(Some(arch), Some(&arch_path), &root, None);
        assert_eq!(dead.len(), 1);
        assert!(dead[0].summary.contains("`src/missing/handler.ts`"), "{}", dead[0].summary);

        let drift = check_architecture_drift(Some(arch), Some(&arch_path), Some(system), &root, None);
        let ids: Vec<&str> = drift.iter().map(|f| f.id.as_str()).collect();
        assert!(ids.contains(&"architecture-frontmatter-invalid"), "{ids:?}");
        assert!(ids.contains(&"architecture-topology-mismatch"), "{ids:?}");
        assert!(ids.contains(&"architecture-layers-missing"), "{ids:?}");

        // Valid alignment produces zero drift findings.
        write(&root, "src/application/usecase.ts", "export {};\n");
        let clean_arch = "---\ntopology: monolith\napi:\n  style: rest\n  errorEnvelope: rfc9457\ndata:\n  migrations: prisma\nlayers:\n  order: [domain, application, transport]\n---\n\n# Arch\n\nSee `src/domain/order.ts`.\n";
        assert!(check_architecture_dead_paths(Some(clean_arch), Some(&arch_path), &root, None).is_empty());
        assert!(check_architecture_drift(Some(clean_arch), Some(&arch_path), Some(system), &root, None).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn architecture_coverage_checks_required_sections() {
        let missing = check_architecture_coverage(Some("# Arch\n\n## System Overview\nOk.\n"), Some("ARCHITECTURE.md"));
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].id, "architecture-md-coverage");
        assert!(missing[0].summary.contains("Containers & Module Boundaries"));

        let complete = "# Arch\n\n## Containers & Module Boundaries\nA\n## Domain Model & Data Ownership\nB\n## API & Event Contracts\nC\n";
        assert!(check_architecture_coverage(Some(complete), Some("ARCHITECTURE.md")).is_empty());
    }

    #[test]
    fn cursor_gate_is_an_auto_finding_and_the_post_edit_hook_is_not() {
        let root = tmp();
        write(&root, ".cursor/skills/platypus/scripts/platypus", "#!/bin/sh\n");
        write(&root, ".cursor/hooks.json", r#"{"version":1,"hooks":{"preToolUse":[{"command":"\".cursor/skills/platypus/scripts/platypus\" hook-before-edit","timeout":5}]}}"#);
        let f = check_hook_installation(&root, None, "cursor", None);
        assert_eq!(f.len(), 1, "{:?}", f.iter().map(|x| &x.id).collect::<Vec<_>>());
        assert_eq!(f[0].id, "cursor-hook-pre-edit-gate");
        assert_eq!(f[0].severity, "auto");
        write(&root, ".cursor/hooks.json", r#"{"version":1,"hooks":{"postToolUse":[{"command":"\".cursor/skills/platypus/scripts/platypus\" hook","matcher":"^Write$","timeout":5}]}}"#);
        assert!(check_hook_installation(&root, None, "cursor", None).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
