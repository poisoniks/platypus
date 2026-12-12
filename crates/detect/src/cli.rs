//! `platypus detect` CLI orchestration, text formatter, and stdin dispatch.

use std::collections::HashMap;
use std::io::Write;

use platypus_common::Io;
use platypus_core::checks::{check_circular_imports, check_project_health_probe};
use platypus_core::findings::Finding;
use platypus_core::inline_ignores::apply_inline_ignores;
use platypus_core::lang::{classify_file, FileKind};
use platypus_core::registry::{filter_by_scopes, rule_scopes};
use serde_json::Value;

use crate::architecture::{load_architecture_for_target, ArchitectureCache};
use crate::config::{
    filter_detection_findings, normalize_ignore_rule, read_detection_config,
    should_ignore_detection_file, DetectionConfig,
};
use crate::detect_text::{detect_text, TextOptions};
use crate::engines::{EngineError, ScanOptions};
use crate::file_system::{build_import_graph_with_lines, walk_dir_reporting};
use crate::github_annotations::{
    format_github_annotations, is_advisory, GITHUB_JSON_CONFLICT, GITHUB_LIST_RULES_CONFLICT,
};
use crate::jsp;
use crate::list_rules::{
    collect_catalog_rules, format_list_rules_ids, format_list_rules_json, format_list_rules_text,
    LIST_RULES_SCAN_ERROR,
};
use crate::sarif::{
    format_sarif, SARIF_GITHUB_CONFLICT, SARIF_JSON_CONFLICT, SARIF_LIST_RULES_CONFLICT,
};
use crate::unused_ignores::{
    merge_unused_ignores, partition_unused_ignores, ScanEngine, NEEDS_INLINE_IGNORES,
};
use crate::util::exists;

pub const USAGE: &str = "Usage: platypus detect [options] [file-or-dir...]

Scan backend files for anti-patterns and architectural issues.

Options:
  --json              Output results as JSON
  --changed           Scan the files git reports as changed under the
                      current directory: modified or staged tracked files
                      and untracked files git does not ignore. Takes no
                      targets
  --quiet             In text mode, only print the final findings count
  --github            Write GitHub Actions annotations for each
                      finding. Not with --json, --sarif or --list-rules
  --sarif             Write a SARIF 2.1.0 log for code scanning.
                      Not with --json, --github or --list-rules
  --list-rules        Print the detector rule catalog and exit. --json
                      for JSON, --quiet for ids only. Takes no targets
  --scope <name>      Only report rules in the given domain.
                      Comma-separated.
  --no-config         Do not apply project config, detector ignores, inline
                      ignore comments, or ARCHITECTURE.md
  --no-inline-ignores Do not honor in-file platypus-disable* ignore comments
  --report-unused-ignores
                      Report inline ignore comments that waived no
                      finding. Not with --no-inline-ignores or
                      --no-config
  --no-architecture   Do not load local ARCHITECTURE.md / .platypus/architecture.json context
  --no-advisory       Suppress advisory findings entirely
  --fix               Apply or preview deterministic fixes (not yet registered)
  --help              Show this help message

Advisory findings:
  Some rules are advisory: detected and listed in a separate section, but never
  counted as failures and never changing the exit code. They stay out of the
  failure count so they never block automation. --no-advisory hides them.

Output streams:
  Human-readable findings go to stderr so stdout stays available for structured
  output. Use --json for JSON on stdout, or redirect text with 2> findings.txt.
  --github writes Actions annotations to stdout (no human findings).
  --sarif writes a SARIF 2.1.0 log to stdout (no human findings). A clean
  scan still writes one, so code scanning can close alerts.
  --list-rules writes the catalog to stdout (no scan).

Exit status:
  0  Scan completed with no primary findings (advisories may still be listed)
  1  At least one requested target could not be scanned
  2  Scan completed with primary findings
  Operational failure takes precedence when a multi-target scan is partial.
  --changed outside a git work tree exits 1 with an error and scans nothing.

Project config:
  Respects .platypus/config.json and .platypus/config.local.json detector
  settings: detector.ignoreRules, detector.ignoreFiles, detector.ignoreValues,
  and detector.architecture.enabled.

Inline ignores:
  In-file comments waive a finding where it lives and travel with the file:
    // platypus-disable-next-line <rule-id>: reason
  platypus-disable applies to the whole file; -line / -next-line are scoped.
  List one or more rule ids (comma-separated), or omit them / use * for all.
  --report-unused-ignores lists each rule in those comments that waived
  nothing, as a warning (unused-ignore) on the same findings stream. A *
  waiver is listed only when it waived no finding at all. Advisory findings
  count as a use.

Examples:
  platypus detect src/
  platypus detect --json .
  platypus detect --json --changed
  platypus detect --github src/
  platypus detect --sarif src/
  platypus detect --list-rules
  platypus detect --report-unused-ignores src/
  platypus detect --no-config src/
";

fn format_finding_summary(count: usize, unused: usize) -> String {
    let unused = unused.min(count);
    let antipatterns = count - unused;
    let ap = format!(
        "{antipatterns} anti-pattern{}",
        if antipatterns == 1 { "" } else { "s" }
    );
    if unused == 0 {
        return format!("{ap} found.");
    }
    let ui = format!(
        "{unused} unused inline ignore{}",
        if unused == 1 { "" } else { "s" }
    );
    if antipatterns == 0 {
        format!("{ui} found.")
    } else {
        format!("{ap} and {ui} found.")
    }
}

fn count_unused_ignores(findings: &[&Finding]) -> usize {
    findings
        .iter()
        .filter(|f| f.antipattern == crate::unused_ignores::UNUSED_IGNORE_ID)
        .count()
}

fn partition_advisory(findings: &[Finding]) -> (Vec<&Finding>, Vec<&Finding>) {
    let mut primary = Vec::new();
    let mut advisory = Vec::new();
    for f in findings {
        if is_advisory(f) {
            advisory.push(f);
        } else {
            primary.push(f);
        }
    }
    (primary, advisory)
}

fn dim(text: &str, stderr_tty: bool) -> String {
    if stderr_tty {
        format!("\x1b[2m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

fn imported_by(f: &Finding) -> Vec<String> {
    match f.extras.get("importedBy") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect(),
        _ => vec![],
    }
}

fn format_findings_body(findings: &[&Finding]) -> Vec<String> {
    let mut grouped: Vec<(String, Vec<&Finding>)> = Vec::new();
    for f in findings {
        if let Some(slot) = grouped.iter_mut().find(|(k, _)| *k == f.file) {
            slot.1.push(f);
        } else {
            grouped.push((f.file.clone(), vec![f]));
        }
    }
    let mut out = Vec::new();
    for (file, items) in grouped {
        let importers = imported_by(items[0]);
        let import_note = if importers.is_empty() {
            String::new()
        } else {
            format!(" (imported by {})", importers.join(", "))
        };
        out.push(format!("\n{file}{import_note}"));
        for item in items {
            let line = if item.line != 0.0 && !item.line.is_nan() {
                format!(
                    "line {}: ",
                    platypus_core::js::number_to_string(item.line)
                )
            } else {
                String::new()
            };
            out.push(format!("  {line}[{}] {}", item.antipattern, item.snippet));
            out.push(format!("    → {}", item.description));
        }
    }
    out
}

fn format_advisory_section(advisory: &[&Finding], stderr_tty: bool) -> String {
    if advisory.is_empty() {
        return String::new();
    }
    let mut lines = vec![format!(
        "\n{}",
        dim("── Advisory (not counted as failures) ──", stderr_tty)
    )];
    for line in format_findings_body(advisory) {
        lines.push(dim(&line, stderr_tty));
    }
    lines.push(dim(
        &format!(
            "\n{} advisory note{}. Suppress with --no-advisory.",
            advisory.len(),
            if advisory.len() == 1 { "" } else { "s" }
        ),
        stderr_tty,
    ));
    lines.join("\n")
}

pub fn format_findings(findings: &[Finding], json_mode: bool, stderr_tty: bool) -> String {
    if json_mode {
        return serde_json::to_string_pretty(findings).unwrap_or_else(|_| "[]".into());
    }
    let (primary, advisory) = partition_advisory(findings);
    let mut out = format_findings_body(&primary);
    out.push(format!(
        "\n{}",
        format_finding_summary(primary.len(), count_unused_ignores(&primary))
    ));
    let section = format_advisory_section(&advisory, stderr_tty);
    if !section.is_empty() {
        out.push(section);
    }
    out.join("\n")
}

struct Exit(i32);

struct Ctx<'a> {
    io: &'a mut Io,
    cwd: String,
    home: String,
    config: DetectionConfig,
    json_mode: bool,
    quiet_mode: bool,
    github_mode: bool,
    sarif_mode: bool,
    architecture_enabled: bool,
    base: ScanOptions,
    cache: ArchitectureCache,
    stdin_tty: bool,
    had_operational_failure: bool,
    files_scanned: usize,
    backend_files_scanned: usize,
    report_unused_ignores: bool,
}

impl<'a> Ctx<'a> {
    fn report_local_scan_failure(&mut self, target: &str, message: &str) {
        self.had_operational_failure = true;
        self.io
            .err(&format!("Error: cannot scan {target}: {message}\n"));
    }

    fn scan_options_for(&mut self, local_path: Option<&str>) -> ScanOptions {
        let (Some(local_path), true) = (local_path, self.architecture_enabled) else {
            return self.base.clone();
        };
        match load_architecture_for_target(
            local_path,
            Some(&mut self.cache),
            &self.cwd,
            &self.home,
        ) {
            Some(arch) => ScanOptions {
                architecture: Some(arch),
                ..self.base.clone()
            },
            None => self.base.clone(),
        }
    }

    fn scan_content(
        &self,
        file_path: &str,
        content: &str,
        options: &ScanOptions,
    ) -> Vec<Finding> {
        let findings = detect_text(
            content,
            file_path,
            &TextOptions {
                profile: options.profile.as_deref(),
                architecture: options.architecture.as_deref(),
                inline_ignores: options.inline_ignores,
                rule_pack: options.rule_pack,
            },
        );
        if !self.report_unused_ignores {
            return findings;
        }
        let engine = ScanEngine::for_file(file_path);
        merge_unused_ignores(
            file_path,
            findings,
            content,
            engine,
            options.architecture.as_deref(),
        )
    }

    fn scan_local_file(
        &mut self,
        file_path: &str,
        options: &ScanOptions,
    ) -> Result<Vec<Finding>, EngineError> {
        let bytes = match std::fs::read(file_path) {
            Ok(b) => b,
            Err(e) => {
                return Err(EngineError::new(match e.kind() {
                    std::io::ErrorKind::PermissionDenied => {
                        format!("EACCES: permission denied, open '{file_path}'")
                    }
                    std::io::ErrorKind::InvalidData => e.to_string(),
                    _ => format!("ENOENT: no such file or directory, open '{file_path}'"),
                }));
            }
        };
        let content = crate::util::decode_utf8(&bytes);
        Ok(self.scan_content(file_path, &content, options))
    }

    fn handle_stdin(&mut self) -> Result<Vec<Finding>, EngineError> {
        let input = self.io.stdin().to_string();
        if let Ok(parsed) = serde_json::from_str::<Value>(&input) {
            let fp = parsed
                .get("tool_input")
                .and_then(|t| t.get("file_path"))
                .and_then(|f| f.as_str())
                .map(|s| s.to_string());
            if let Some(fp) = fp {
                if !fp.is_empty() && exists(&fp) {
                    let opts = self.scan_options_for(Some(&fp));
                    return self.scan_local_file(&fp, &opts);
                }
            }
        }
        let opts = self.scan_options_for(None);
        let found = detect_text(
            &input,
            "<stdin>",
            &TextOptions {
                profile: opts.profile.as_deref(),
                architecture: opts.architecture.as_deref(),
                inline_ignores: opts.inline_ignores,
                rule_pack: opts.rule_pack,
            },
        );
        if self.report_unused_ignores {
            return Ok(merge_unused_ignores(
                "<stdin>",
                found,
                &input,
                ScanEngine::for_file("<stdin>"),
                opts.architecture.as_deref(),
            ));
        }
        Ok(found)
    }
}

pub fn run_detect(args: &[String], io: &mut Io) -> i32 {
    run_detect_with_pack(args, io, None)
}

#[derive(Debug, Clone)]
pub struct FullScan {
    pub root: String,
    pub files_scanned: usize,
    pub backend_files_scanned: usize,
    pub findings: Vec<Finding>,
    pub ruleset: Vec<String>,
}

fn is_backend_file(file: &str) -> bool {
    classify_file(file) != FileKind::Unknown
}

pub fn run_detect_reporting(
    args: &[String],
    io: &mut Io,
    rule_pack: Option<&'static dyn platypus_core::rule_pack::RulePack>,
    report: &mut Option<FullScan>,
) -> i32 {
    match detect_cli(args, io, rule_pack, Some(report)) {
        Ok(code) => code,
        Err(Exit(code)) => code,
    }
}

pub fn run_detect_with_pack(
    args: &[String],
    io: &mut Io,
    rule_pack: Option<&'static dyn platypus_core::rule_pack::RulePack>,
) -> i32 {
    match detect_cli(args, io, rule_pack, None) {
        Ok(code) => code,
        Err(Exit(code)) => code,
    }
}

fn detect_cli(
    args_in: &[String],
    io: &mut Io,
    rule_pack: Option<&'static dyn platypus_core::rule_pack::RulePack>,
    report: Option<&mut Option<FullScan>>,
) -> Result<i32, Exit> {
    let mut args: Vec<String> = args_in
        .iter()
        .map(|a| match a.as_str() {
            "-json" => "--json".to_string(),
            "-fast" => "--fast".to_string(),
            _ => a.clone(),
        })
        .collect();
    if args.first().map(String::as_str) == Some("detect") {
        args.remove(0);
    }
    let has = |args: &[String], flag: &str| args.iter().any(|a| a == flag);
    let json_mode = has(&args, "--json");
    let quiet_mode = has(&args, "--quiet");
    let github_mode = has(&args, "--github");
    let sarif_mode = has(&args, "--sarif");
    let help_mode = has(&args, "--help");
    let no_advisory = has(&args, "--no-advisory");
    let changed_mode = has(&args, "--changed");
    if has(&args, "--fast") {
        io.err("Note: --fast is deprecated and ignored. The full scan is fast now and runs every rule.\n");
    }
    let config_enabled = !has(&args, "--no-config");
    let cwd = io.cwd.to_string_lossy().into_owned();
    let detection_config = if config_enabled {
        read_detection_config(&cwd)
    } else {
        DetectionConfig::raw()
    };
    let scopes_valid = rule_scopes().join(", ");
    let mut scopes: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let inline = args[i].starts_with("--scope=");
        if args[i] != "--scope" && !inline {
            i += 1;
            continue;
        }
        let value: Option<String> = if inline {
            Some(args[i]["--scope=".len()..].to_string())
        } else {
            args.get(i + 1).cloned()
        };
        let parsed: Vec<String> = match value {
            Some(v) if !v.starts_with("--") => v
                .split(',')
                .map(|s| platypus_core::js::trim(s).to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            _ => vec![],
        };
        if parsed.is_empty() {
            io.err(&format!(
                "Error: --scope requires a value. Valid scopes: {scopes_valid}\n"
            ));
            return Err(Exit(1));
        }
        scopes.extend(parsed);
        let n = if inline { 1 } else { 2 };
        for _ in 0..n {
            if i < args.len() {
                args.remove(i);
            }
        }
    }
    let valid = rule_scopes();
    let unknown: Vec<&String> = scopes
        .iter()
        .filter(|s| !valid.contains(&s.as_str()))
        .collect();
    if !unknown.is_empty() {
        let list: Vec<&str> = unknown.iter().map(|s| s.as_str()).collect();
        io.err(&format!(
            "Error: unknown --scope value(s): {}. Valid scopes: {scopes_valid}\n",
            list.join(", ")
        ));
        return Err(Exit(1));
    }
    let architecture_enabled = config_enabled
        && !has(&args, "--no-architecture")
        && detection_config.architecture_not_disabled();
    let inline_ignores_enabled = config_enabled && !has(&args, "--no-inline-ignores");
    let report_unused_ignores = has(&args, "--report-unused-ignores");
    let base = ScanOptions {
        inline_ignores: inline_ignores_enabled && !report_unused_ignores,
        architecture: None,
        profile: None,
        rule_pack,
    };
    let targets: Vec<String> = args
        .iter()
        .filter(|a| !a.starts_with("--"))
        .cloned()
        .collect();

    if help_mode {
        io.out(USAGE);
        return Ok(0);
    }
    if has(&args, "--write") {
        io.err("Error: --write requires --fix\n");
        return Err(Exit(1));
    }
    if args
        .iter()
        .any(|a| a == "--rule" || a.starts_with("--rule="))
    {
        io.err("Error: --rule requires --fix\n");
        return Err(Exit(1));
    }
    if has(&args, "--list-rules") {
        if github_mode {
            io.err(GITHUB_LIST_RULES_CONFLICT);
            return Err(Exit(1));
        }
        if sarif_mode {
            io.err(SARIF_LIST_RULES_CONFLICT);
            return Err(Exit(1));
        }
        if !targets.is_empty() || changed_mode {
            io.err(LIST_RULES_SCAN_ERROR);
            return Err(Exit(1));
        }
        let rules = collect_catalog_rules(&scopes, no_advisory);
        if json_mode {
            io.out(&format!("{}\n", format_list_rules_json(&rules)));
        } else if quiet_mode {
            io.out(&format_list_rules_ids(&rules));
        } else {
            io.out(&format_list_rules_text(&rules));
        }
        return Ok(0);
    }
    if sarif_mode && json_mode {
        io.err(SARIF_JSON_CONFLICT);
        return Err(Exit(1));
    }
    if sarif_mode && github_mode {
        io.err(SARIF_GITHUB_CONFLICT);
        return Err(Exit(1));
    }
    if github_mode && json_mode {
        io.err(GITHUB_JSON_CONFLICT);
        return Err(Exit(1));
    }
    if report_unused_ignores && !inline_ignores_enabled {
        io.err(NEEDS_INLINE_IGNORES);
        return Err(Exit(1));
    }
    if changed_mode && !targets.is_empty() {
        io.err("Error: --changed scans the files git reports as changed and takes no targets\n");
        return Err(Exit(1));
    }
    let changed: Option<Vec<String>> = if changed_mode {
        match crate::changed::changed_backend_files(&cwd, &detection_config.extensions) {
            Some(files) => Some(files),
            None => {
                io.err(crate::changed::NOT_A_REPO);
                return Err(Exit(crate::changed::NOT_A_REPO_EXIT));
            }
        }
    } else {
        None
    };

    let stdin_tty = io.stdin_is_tty;
    let stderr_tty = stderr_is_tty();
    let home = io
        .home()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut ctx = Ctx {
        io,
        cwd: cwd.clone(),
        home,
        config: detection_config,
        json_mode,
        quiet_mode,
        github_mode,
        sarif_mode,
        architecture_enabled,
        base,
        cache: ArchitectureCache::new(),
        stdin_tty,
        had_operational_failure: false,
        files_scanned: 0,
        backend_files_scanned: 0,
        report_unused_ignores,
    };

    let mut all: Vec<Finding> = Vec::new();
    if changed.as_ref().is_some_and(|files| files.is_empty()) {
        if !json_mode && !quiet_mode && !github_mode {
            ctx.io.err("No changed files to scan.\n");
        }
    } else if !stdin_tty && targets.is_empty() && changed.is_none() {
        all = ctx.handle_stdin().map_err(|e| fatal(ctx.io, e))?;
    } else {
        let paths: Vec<String> = if let Some(files) = changed.as_ref() {
            files.clone()
        } else if targets.is_empty() {
            vec![cwd.clone()]
        } else {
            targets.clone()
        };
        scan_targets(&mut ctx, &paths, &mut all)?;
    }

    let unused_reports = if ctx.report_unused_ignores {
        let (rest, unused) = partition_unused_ignores(std::mem::take(&mut all));
        all = rest;
        unused
    } else {
        Vec::new()
    };
    all = filter_detection_findings(all, &ctx.config);
    let scope_refs: Vec<&str> = scopes.iter().map(|s| s.as_str()).collect();
    all = filter_by_scopes(all, &scope_refs, |f: &Finding| f.antipattern.as_str());
    if no_advisory {
        all.retain(|f| !is_advisory(f));
    }
    if let Some(report) = report {
        let whole = changed.is_none()
            && (stdin_tty || !targets.is_empty())
            && targets.len() <= 1
            && scopes.is_empty()
            && !ctx.had_operational_failure;
        let root = match targets.first() {
            None => Some(cwd.clone()),
            Some(t) => Some(jsp::resolve(&cwd, &[t.as_str()])),
        };
        if let Some(root) = root.filter(|r| whole && std::path::Path::new(r).is_dir()) {
            let mut ruleset: Vec<String> = platypus_core::registry::all_antipatterns()
                .map(|ap| ap.id.to_string())
                .filter(|id| {
                    !ctx.config
                        .ignore_rules
                        .iter()
                        .any(|r| normalize_ignore_rule(r) == *id)
                })
                .collect();
            ruleset.sort();
            ruleset.dedup();
            let mut files = ctx.config.ignore_files.clone();
            files.sort();
            let mut values: Vec<String> = ctx
                .config
                .ignore_values
                .iter()
                .map(|v| serde_json::json!([v.rule, v.value, v.files]).to_string())
                .collect();
            values.sort();
            let mut extensions: Vec<String> = ctx
                .config
                .extensions
                .iter()
                .map(|e| serde_json::json!([e.ext, e.engine]).to_string())
                .collect();
            extensions.sort();
            let mut arch_policies: Vec<String> = ctx
                .cache
                .iter()
                .filter_map(|(key, arch)| {
                    let mut arch = (**arch.as_ref()?).clone();
                    arch.source_path = None;
                    arch.sidecar_path = None;
                    arch.md_newer_than_json = false;
                    let dir = key.strip_prefix("root:").unwrap_or(key);
                    let dir = std::path::Path::new(dir)
                        .strip_prefix(&root)
                        .map(|p| p.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_else(|_| "<outside>".to_string());
                    Some(format!("architecture:{dir}={arch:?}"))
                })
                .collect();
            arch_policies.sort();
            ruleset.extend(arch_policies);
            ruleset.extend([
                format!("config={config_enabled}"),
                format!("inline-ignores={inline_ignores_enabled}"),
                format!("architecture={architecture_enabled}"),
                format!("no-advisory={no_advisory}"),
                format!(
                    "advisory-rules={}",
                    ctx.config.advisory_rules.as_deref().unwrap_or("")
                ),
                format!("ignore-files={}", serde_json::json!(files)),
                format!("ignore-values={}", serde_json::json!(values)),
                format!("extensions={}", serde_json::json!(extensions)),
            ]);
            *report = Some(FullScan {
                root,
                files_scanned: ctx.files_scanned,
                backend_files_scanned: ctx.backend_files_scanned,
                findings: all.clone(),
                ruleset,
            });
        }
    }
    all.extend(unused_reports);
    let (primary, advisory) = partition_advisory(&all);
    let (primary_len, advisory_len) = (primary.len(), advisory.len());
    let unused_len = count_unused_ignores(&primary);
    let exit_code = if ctx.had_operational_failure {
        1
    } else if primary_len > 0 {
        2
    } else {
        0
    };
    if !all.is_empty() {
        if json_mode {
            let text = format_findings(&all, true, stderr_tty);
            ctx.io.out(&format!("{text}\n"));
        } else if github_mode {
            let workspace = ctx.io.env("GITHUB_WORKSPACE");
            let text = format_github_annotations(&all, &ctx.cwd, workspace);
            if !text.is_empty() {
                ctx.io.out(&text);
            }
        } else if sarif_mode {
            emit_sarif(&mut ctx, &all, &scopes, no_advisory);
        } else if quiet_mode {
            ctx.io.err(&format!(
                "{}\n",
                format_finding_summary(primary_len, unused_len)
            ));
            if advisory_len > 0 {
                let note = dim(
                    &format!(
                        "{advisory_len} advisory note{} (not counted).",
                        if advisory_len == 1 { "" } else { "s" }
                    ),
                    stderr_tty,
                );
                ctx.io.err(&format!("{note}\n"));
            }
        } else {
            let text = format_findings(&all, false, stderr_tty);
            ctx.io.err(&format!("{text}\n"));
        }
        return Ok(exit_code);
    }
    if json_mode {
        if !ctx.had_operational_failure {
            ctx.io.out("[]\n");
        }
    } else if sarif_mode {
        emit_sarif(&mut ctx, &all, &scopes, no_advisory);
    }
    Ok(exit_code)
}

fn emit_sarif(ctx: &mut Ctx, findings: &[Finding], scopes: &[String], no_advisory: bool) {
    let rules = collect_catalog_rules(scopes, no_advisory);
    let text = format_sarif(
        findings,
        &rules,
        &ctx.cwd,
        ctx.io.env("GITHUB_WORKSPACE"),
        env!("CARGO_PKG_VERSION"),
        !ctx.had_operational_failure,
    );
    ctx.io.out(&format!("{text}\n"));
}

const LARGE_SCAN_FILES: usize = 500;

fn node_scan_error(path: &str, err: &std::io::Error) -> String {
    let syscall = if std::fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false) {
        "scandir"
    } else {
        "open"
    };
    match err.kind() {
        std::io::ErrorKind::NotFound => {
            format!("ENOENT: no such file or directory, {syscall} '{path}'")
        }
        std::io::ErrorKind::PermissionDenied => {
            format!("EACCES: permission denied, {syscall} '{path}'")
        }
        _ => format!("{err}"),
    }
}

fn fatal(io: &mut Io, e: EngineError) -> Exit {
    io.err(&format!("{}\n", e.message));
    Exit(1)
}

fn scan_targets(ctx: &mut Ctx, paths: &[String], all: &mut Vec<Finding>) -> Result<(), Exit> {
    for target in paths {
        let resolved = jsp::resolve(&ctx.cwd, &[target]);
        let Ok(stat) = std::fs::metadata(&resolved) else {
            ctx.had_operational_failure = true;
            ctx.io.err(&format!("Warning: cannot access {target}\n"));
            continue;
        };
        if stat.is_dir() {
            let cwd = ctx.cwd.clone();
            let mut walk_failures: Vec<(String, String)> = Vec::new();
            let files: Vec<String> =
                walk_dir_reporting(&resolved, &ctx.config.extensions, &mut |dir, err| {
                    walk_failures.push((dir.to_string(), node_scan_error(dir, err)));
                })
                .into_iter()
                .filter(|f| !should_ignore_detection_file(f, &cwd, &ctx.config))
                .collect();
            for (dir, message) in walk_failures {
                ctx.report_local_scan_failure(&dir, &message);
            }
            if files.len() > LARGE_SCAN_FILES
                && ctx.stdin_tty
                && !ctx.json_mode
                && !ctx.quiet_mode
                && !ctx.github_mode
                && !ctx.sarif_mode
            {
                let place = if target == "." || target == "./" {
                    "this folder".to_string()
                } else {
                    target.to_string()
                };
                ctx.io.err(&format!(
                    "\nFound {} files in {}.\nScanning may take a while.\nTarget a specific subdirectory to narrow scope.\n",
                    files.len(),
                    place,
                ));
                if !confirm(ctx.io, "Continue?") {
                    ctx.io.err("Aborted.\n");
                    return Err(Exit(0));
                }
            }
            let mut read_failures: Vec<(String, String)> = Vec::new();
            let graph_with_contents = build_import_graph_with_lines(&files, &mut |file, err| {
                read_failures.push((file.to_string(), node_scan_error(file, err)));
            });
            for (file, message) in read_failures {
                ctx.report_local_scan_failure(&file, &message);
            }
            let mut imported_by_map: HashMap<String, Vec<String>> = HashMap::new();
            let mut content_map: HashMap<String, String> = HashMap::new();
            let mut edges_with_lines: Vec<(String, Vec<(String, usize)>)> = Vec::new();
            let mut project_contents: Vec<(String, String)> = Vec::new();

            for (importer, imports, content) in graph_with_contents {
                for (imported, _) in &imports {
                    let entry = imported_by_map.entry(imported.clone()).or_default();
                    if !entry.contains(&importer) {
                        entry.push(importer.clone());
                    }
                }
                content_map.insert(importer.clone(), content.clone());
                project_contents.push((importer.clone(), content));
                edges_with_lines.push((importer, imports));
            }

            for (file, content) in &project_contents {
                let opts = ctx.scan_options_for(Some(file));
                let mut file_findings = ctx.scan_content(file, content, &opts);
                ctx.files_scanned += 1;
                if is_backend_file(file) {
                    ctx.backend_files_scanned += 1;
                }
                if let Some(importers) = imported_by_map.get(file) {
                    if !importers.is_empty() {
                        let names: Vec<Value> = importers
                            .iter()
                            .map(|f| Value::String(jsp::basename(f)))
                            .collect();
                        for f in &mut file_findings {
                            f.extras
                                .insert("importedBy".into(), Value::Array(names.clone()));
                        }
                    }
                }
                all.extend(file_findings);
            }

            // Cross-file checks: `circular-module-import` & `missing-health-probe`
            let mut cross_findings = check_circular_imports(&edges_with_lines);
            cross_findings.extend(check_project_health_probe(&project_contents));
            for f in cross_findings {
                let kept = if ctx.base.inline_ignores {
                    let src = content_map.get(&f.file).map(String::as_str);
                    apply_inline_ignores(vec![f], src)
                } else {
                    vec![f]
                };
                all.extend(kept);
            }
        } else if stat.is_file() {
            let cwd = ctx.cwd.clone();
            if should_ignore_detection_file(&resolved, &cwd, &ctx.config) {
                continue;
            }
            let opts = ctx.scan_options_for(Some(&resolved));
            match ctx.scan_local_file(&resolved, &opts) {
                Ok(f) => all.extend(f),
                Err(e) => {
                    let message = e.message.clone();
                    ctx.report_local_scan_failure(target, &message);
                }
            }
        }
    }
    Ok(())
}

fn confirm(io: &mut Io, question: &str) -> bool {
    io.err(&format!("{question} [Y/n] "));
    let _ = io.stderr.flush();
    let mut answer = String::new();
    let _ = std::io::stdin().read_line(&mut answer);
    let a = platypus_core::js::trim(&answer);
    a.is_empty() || a.eq_ignore_ascii_case("y") || a.eq_ignore_ascii_case("yes")
}

fn stderr_is_tty() -> bool {
    #[cfg(unix)]
    {
        extern "C" {
            fn isatty(fd: i32) -> i32;
        }
        unsafe { isatty(2) == 1 }
    }
    #[cfg(not(unix))]
    {
        std::io::IsTerminal::is_terminal(&std::io::stderr())
    }
}
