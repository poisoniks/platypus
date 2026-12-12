//! `platypus doctor`: report drift across `SYSTEM.md`, `ARCHITECTURE.md`,
//! `.platypus/architecture.json`, `.platypus/config.json`, service briefs,
//! and the architecture hook.

use crate::artifact_schema::{read_system_schema_version, stamp_system_schema, SYSTEM_SCHEMA_VERSION};
use crate::context::*;
use crate::jsp;
use crate::staleness::*;
use crate::staleness_deep::*;
use crate::target_args::{parse_target_options, TargetOptions};
use crate::util::{exists, json_pretty, opt_string, Env};
use platypus_common::Io;
use serde_json::{Map, Value};

struct Flags {
    json: bool,
    fix: bool,
    help: bool,
}

fn parse_args(argv: &[String]) -> Result<(Flags, TargetOptions), String> {
    let mut flags = Flags { json: false, fix: false, help: false };
    let mut passthrough: Vec<String> = Vec::new();
    for a in argv {
        match a.as_str() {
            "--json" => flags.json = true,
            "--fix" => flags.fix = true,
            "--help" | "-h" => flags.help = true,
            _ => passthrough.push(a.clone()),
        }
    }
    let t = parse_target_options(&passthrough, true)?;
    Ok((flags, t))
}

fn usage() -> String {
    [
        "Usage: platypus doctor [--json] [--fix] [--target <path>]",
        "",
        "Report drift between this project's Platypus artifacts and what the",
        "installed version reads: SYSTEM.md, ARCHITECTURE.md and its sidecar,",
        ".platypus/config.json, service briefs, and the architecture hook.",
        "",
        "  --json           Emit findings as JSON.",
        "  --fix            Apply the mechanical migrations (severity \"auto\") only.",
        "  --target <path>  Select a workspace in a monorepo.",
    ]
    .join("\n")
}

struct Report {
    ctx: Ctx,
    project_root: String,
    abs_system_path: Option<String>,
    sidecar_candidates: Vec<String>,
    findings: Vec<Finding>,
    workspaces: Vec<WorkspaceRow>,
    rule_registry_available: bool,
}

fn read_project_root_patterns(repo_root: &str) -> Vec<String> {
    if repo_root.is_empty() {
        return vec![];
    }
    read_platypus_project_roots(repo_root)
}

fn collect(cwd: &str, target: &TargetOptions, env: &Env, provider: &crate::provider::Provider) -> Report {
    let provider_id = provider.id.as_str();
    let ctx = load_context(cwd, target, env);
    let project_root = if ctx.project_root.is_empty() { cwd.to_string() } else { ctx.project_root.clone() };
    let abs_system_path = ctx.system_path.as_deref().map(|p| jsp::resolve(cwd, &[p]));
    let abs_architecture_path = ctx.architecture_path.as_deref().map(|p| jsp::resolve(cwd, &[p]));
    let sidecar_candidates = architecture_sidecar_candidates_for(&project_root, Some(&ctx.context_dir));
    let known = load_known_rule_ids();
    let selection = resolve_workspace_selection(cwd, target, env);
    let workspace_candidates: Vec<TargetCandidate> = selection.map(|s| s.target_candidates).unwrap_or_default();
    let (ws_findings, workspaces) = check_workspaces(&ctx.repo_root, &workspace_candidates);

    let boot = collect_boot_finding_groups(
        &ctx,
        cwd,
        &BootExtras {
            abs_architecture_path: abs_architecture_path.clone(),
            sidecar_candidates: sidecar_candidates.clone(),
            project_root_patterns: Some(read_project_root_patterns(&ctx.repo_root)),
            target_candidates: workspace_candidates,
        },
    );
    let mut findings: Vec<Finding> = Vec::new();
    findings.extend(boot.system);
    findings.extend(boot.architecture_sidecar);
    findings.extend(boot.architecture_drift);
    findings.extend(check_architecture_drift(
        ctx.architecture.as_deref(),
        abs_architecture_path.as_deref(),
        ctx.system.as_deref(),
        &project_root,
        Some(&ctx.repo_root),
    ));
    findings.extend(crate::architecture_compact::check_sprawl(
        ctx.architecture.as_deref(),
        ctx.architecture_path.as_deref(),
        cwd,
    ));
    findings.extend(check_architecture_coverage(
        ctx.architecture.as_deref(),
        ctx.architecture_path.as_deref(),
    ));
    findings.extend(boot.config);
    findings.extend(check_detector_ignores(&project_root, known.as_deref()));
    findings.extend(boot.service_briefs);
    findings.extend(crate::context_cli::check_hook_not_installed(&ctx, cwd, env, provider));
    let user_manifest = crate::context_cli::user_hook_manifest(provider_id, cwd, env);
    findings.extend(check_hook_installation(&project_root, Some(&ctx.repo_root), provider_id, user_manifest.as_deref()));
    findings.extend(boot.project_roots);
    findings.extend(ws_findings);

    Report {
        ctx,
        project_root,
        abs_system_path,
        sidecar_candidates,
        findings,
        workspaces,
        rule_registry_available: known.is_some(),
    }
}

fn rel(file_path: &str, root: &str) -> String {
    let v = jsp::relative("/", root, file_path);
    if !v.is_empty() && !v.starts_with("..") {
        jsp::to_posix(&v)
    } else {
        file_path.to_string()
    }
}

struct Fixes {
    applied: Vec<String>,
    skipped: Vec<(String, String)>,
}

fn apply_fixes(report: &Report) -> Fixes {
    let mut applied = Vec::new();
    let mut skipped: Vec<(String, String)> = Vec::new();
    for entry in &report.findings {
        if entry.severity != "auto" {
            skipped.push((entry.id.clone(), "needs a decision from the user".to_string()));
            continue;
        }
        if entry.id == "architecture-sidecar-legacy-path" {
            let canonical = report.sidecar_candidates.first();
            let present = report.sidecar_candidates.iter().find(|c| exists(c));
            let (Some(canonical), Some(present)) = (canonical, present) else { continue };
            if jsp::resolve(canonical, &[]) == jsp::resolve(present, &[]) {
                continue;
            }
            if exists(canonical) {
                skipped.push((entry.id.clone(), format!("{} already exists; not overwriting", rel(canonical, &report.project_root))));
                continue;
            }
            let _ = std::fs::create_dir_all(jsp::dirname(canonical));
            let _ = std::fs::rename(present, canonical);
            applied.push(format!("Moved {} to {}.", rel(present, &report.project_root), rel(canonical, &report.project_root)));
            continue;
        }
        if entry.id == "cursor-hook-pre-edit-gate" {
            let Some(path) = entry.path.as_deref() else { continue };
            let abs = if jsp::is_absolute(path) { path.to_string() } else { jsp::join(&[&report.project_root, path]) };
            let migrated = std::fs::read_to_string(&abs)
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| crate::hook_markers::migrate_cursor_gate_in_place(&v));
            match migrated {
                Some(next) => {
                    let body = format!("{}\n", json_pretty(&next));
                    if std::fs::write(&abs, body).is_ok() {
                        applied.push(format!("Moved the architecture hook in {} from preToolUse to postToolUse.", rel(&abs, &report.project_root)));
                    } else {
                        skipped.push((entry.id.clone(), format!("could not write {}", rel(&abs, &report.project_root))));
                    }
                }
                None => skipped.push((entry.id.clone(), "the gate entry is not in the launcher form; run `platypus hooks on`".to_string())),
            }
            continue;
        }
        skipped.push((entry.id.clone(), "no automatic migration implemented".to_string()));
    }
    if let (Some(sp), Some(system)) = (&report.abs_system_path, report.ctx.system.as_deref()) {
        if !system.is_empty()
            && read_system_schema_version(system).is_none()
            && !report.findings.iter().any(|f| f.id == "system-schema-legacy")
        {
            let _ = std::fs::write(sp, stamp_system_schema(system, SYSTEM_SCHEMA_VERSION));
            applied.push(format!("Stamped {} as system-schema {}.", rel(sp, &report.project_root), SYSTEM_SCHEMA_VERSION));
        }
    }
    Fixes { applied, skipped }
}

fn render_text(report: &Report, fixes: Option<&Fixes>, cwd: &str, command: &str, self_cmd: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let pr = rel(&report.project_root, cwd);
    lines.push(format!("Platypus doctor: {}", if pr.is_empty() { "." } else { &pr }));
    if report.ctx.is_monorepo {
        let rr = rel(&report.ctx.repo_root, cwd);
        lines.push(format!("Monorepo, repo root {}.", if rr.is_empty() { "." } else { &rr }));
    }
    lines.push(String::new());
    if report.findings.is_empty() {
        lines.push("No drift found. Every artifact matches what this version reads.".to_string());
    } else {
        for (severity, label) in [("route", "needs a command"), ("mention", "worth saying"), ("auto", "automatic")] {
            let group: Vec<&Finding> = report.findings.iter().filter(|f| f.severity == severity).collect();
            if group.is_empty() {
                continue;
            }
            lines.push(format!("{} ({}):", label, group.len()));
            for f in group {
                lines.push(format!("  {}{}", f.id, f.path.as_ref().filter(|p| !p.is_empty()).map(|p| format!("  [{}]", p)).unwrap_or_default()));
                lines.push(format!("    {}", f.summary));
                lines.push(format!("    → {}", f.fix));
            }
            lines.push(String::new());
        }
    }
    if !report.workspaces.is_empty() {
        lines.push("Workspaces:".to_string());
        for w in &report.workspaces {
            lines.push(format!(
                "  {}  system: {}  architecture: {}{}",
                w.path,
                w.system_status,
                w.architecture_status,
                w.topology.as_ref().filter(|p| !p.is_empty()).map(|p| format!("  topology: {}", p)).unwrap_or_default()
            ));
        }
        lines.push(String::new());
    }
    if !report.rule_registry_available {
        lines.push("Note: the bundled detector could not be resolved, so ignored rule ids were not validated.".to_string());
        lines.push(String::new());
    }
    if let Some(f) = fixes {
        lines.push(if f.applied.is_empty() { "Applied nothing.".to_string() } else { "Applied:".to_string() });
        for a in &f.applied {
            lines.push(format!("  {}", a));
        }
        let held: Vec<&(String, String)> = f.skipped.iter().filter(|(_, r)| r != "needs a decision from the user").collect();
        if !held.is_empty() {
            lines.push("Left alone:".to_string());
            for (id, reason) in held {
                lines.push(format!("  {}: {}", id, reason));
            }
        }
    } else if report.findings.iter().any(|f| f.severity == "auto") {
        lines.push(format!(
            "Run `{} doctor --fix` to apply the automatic migrations, or `{} doctor` to work through all of them.",
            self_cmd, command
        ));
    }
    lines.join("\n")
}

fn self_cmd(env: &Env) -> String {
    env.get("PLATYPUS_SELF")
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .map(|v| platypus_common::launcher::spell_self(&v))
        .unwrap_or_else(|| "platypus".to_string())
}

pub fn report_for_skills(skill_dirs: &[String], cwd: &str, env: &Env) -> Option<(String, String)> {
    let mut merged: Option<(Report, String)> = None;
    for dir in skill_dirs {
        let mut env = env.clone();
        env.insert("PLATYPUS_SKILL_DIR".to_string(), dir.clone());
        env.remove("PLATYPUS_PROVIDER_ID");
        let provider = crate::provider::detect(&env, cwd);
        let report = collect(cwd, &TargetOptions::default(), &env, &provider);
        match &mut merged {
            None => merged = Some((report, provider.command)),
            Some((first, _)) => {
                for finding in report.findings {
                    if !first.findings.contains(&finding) {
                        first.findings.push(finding);
                    }
                }
            }
        }
    }
    let (report, command) = merged?;
    Some((render_text(&report, None, cwd, &command, &self_cmd(env)), command))
}

pub fn run(args: &[String], io: &mut Io) -> i32 {
    let cwd = io.cwd.to_string_lossy().into_owned();
    let env = io.env.clone();
    let provider = crate::provider::detect(&env, &cwd);
    let self_cmd = self_cmd(&env);
    let (flags, target) = match parse_args(args) {
        Ok(v) => v,
        Err(msg) => {
            io.err(&format!("{}\n", msg));
            return 1;
        }
    };
    if flags.help {
        io.out(&format!("{}\n", usage()));
        return 0;
    }
    let report = collect(&cwd, &target, &env, &provider);
    let fixes = if flags.fix { Some(apply_fixes(&report)) } else { None };
    if flags.json {
        let mut m = Map::new();
        m.insert("projectRoot".into(), Value::String(report.project_root.clone()));
        m.insert("repoRoot".into(), Value::String(report.ctx.repo_root.clone()));
        m.insert("isMonorepo".into(), Value::Bool(report.ctx.is_monorepo));
        m.insert("systemPath".into(), opt_string(&report.ctx.system_path));
        m.insert("architecturePath".into(), opt_string(&report.ctx.architecture_path));
        m.insert("topology".into(), opt_string(&report.ctx.topology));
        m.insert("ruleRegistryAvailable".into(), Value::Bool(report.rule_registry_available));
        m.insert("findings".into(), Value::Array(report.findings.iter().map(|f| f.to_value()).collect()));
        m.insert("workspaces".into(), Value::Array(report.workspaces.iter().map(|w| w.to_value()).collect()));
        if let Some(f) = &fixes {
            let mut fm = Map::new();
            fm.insert("applied".into(), Value::Array(f.applied.iter().cloned().map(Value::String).collect()));
            fm.insert(
                "skipped".into(),
                Value::Array(
                    f.skipped
                        .iter()
                        .map(|(id, reason)| {
                            let mut e = Map::new();
                            e.insert("id".into(), Value::String(id.clone()));
                            e.insert("reason".into(), Value::String(reason.clone()));
                            Value::Object(e)
                        })
                        .collect(),
                ),
            );
            m.insert("fixes".into(), Value::Object(fm));
        }
        io.out(&format!("{}\n", json_pretty(&Value::Object(m))));
        return 0;
    }
    io.out(&format!("{}\n", render_text(&report, fixes.as_ref(), &cwd, &provider.command, &self_cmd)));
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compacted_architecture_with_large_frontmatter_does_not_need_compacting_again() {
        let root = std::env::temp_dir().join(format!("platypus-doctor-compact-{}", std::process::id()));
        let dir = root.join("api");
        std::fs::create_dir_all(&dir).unwrap();
        let notes: String = (0..90).map(|n| format!("  svc-{n:02}: \"module-{n}\"\n")).collect();
        let arch = format!("---\nname: Example\ntopology: monolith\nmodules:\n{notes}---\n\n# Example\n\n## Containers & Module Boundaries\n\nConsult this section on demand.\n");
        std::fs::write(dir.join("ARCHITECTURE.md"), &arch).unwrap();
        let cwd = root.to_string_lossy();
        let args = vec!["--target".into(), "api".into()];
        let target = crate::target_args::parse_target_options(&args, true).unwrap();
        let env = Env::new();
        let provider = crate::provider::detect(&env, &cwd);
        let before = collect(&cwd, &target, &env, &provider);
        assert!(before.findings.iter().any(|f| f.id == "architecture-md-sprawl"));
        let (mut io, cap) = Io::captured("", root.clone(), env.clone());
        let mut compact_args = args;
        compact_args.push("--write".into());
        assert_eq!(crate::architecture_compact::run(&compact_args, &mut io), 0, "{}", String::from_utf8_lossy(&cap.stderr.borrow()));
        let compacted = std::fs::read_to_string(dir.join("ARCHITECTURE.md")).unwrap();
        assert!(compacted.len() > crate::architecture_map::MAP_BUDGET);
        assert_eq!(std::fs::read_to_string(dir.join(crate::architecture_compact::ARCHIVE)).unwrap(), arch);
        let lookup = crate::architecture_lookup::lookup(&compacted, "api/ARCHITECTURE.md", &dir, &["Boundaries".into()]);
        assert!(lookup.contains("Consult this section on demand."), "{lookup}");
        let after = collect(&cwd, &target, &env, &provider);
        assert!(!after.findings.iter().any(|f| f.id == "architecture-md-sprawl"));
        std::fs::remove_file(dir.join(crate::architecture_compact::ARCHIVE)).unwrap();
        let missing = collect(&cwd, &target, &env, &provider);
        assert!(!missing.findings.iter().any(|f| f.id == "architecture-md-sprawl"));
        let finding = missing.findings.iter().find(|f| f.id == "architecture-archive-missing").unwrap();
        assert!(finding.summary.contains(".platypus/architecture-full.md"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
