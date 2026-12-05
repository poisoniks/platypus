//! `impeccable detect` CLI orchestration, text formatter, and stdin dispatch.

use std::collections::BTreeSet;
use std::io::Write;

use impeccable_common::Io;
use impeccable_core::findings::Finding;
use impeccable_core::registry::{filter_by_scopes, rule_scopes};
use serde_json::Value;

use crate::config::{
    filter_detection_findings, normalize_ignore_rule, read_detection_config,
    should_ignore_detection_file, DetectionConfig,
};
use crate::design_system::{load_design_system_for_target, DesignSystemCache};
use crate::detect_text::{detect_text, ext_from_file_path, TextOptions};
use crate::engines::{EngineError, ScanOptions};
use crate::file_system::{build_import_graph_reporting, walk_dir_reporting};
use crate::github_annotations::{
    format_github_annotations, is_advisory, GITHUB_JSON_CONFLICT, GITHUB_LIST_RULES_CONFLICT,
};
use crate::jsp;
use crate::list_rules::{
    collect_catalog_rules, format_list_rules_ids, format_list_rules_json, format_list_rules_text,
    LIST_RULES_SCAN_ERROR,
};
use crate::project_tokens::{may_need_tokens, ProjectTokens};
use crate::sarif::{
    format_sarif, SARIF_GITHUB_CONFLICT, SARIF_JSON_CONFLICT, SARIF_LIST_RULES_CONFLICT,
};
use crate::unused_ignores::{
    merge_unused_ignores, partition_unused_ignores, ScanEngine, NEEDS_INLINE_IGNORES,
};
use crate::util::exists;

pub const USAGE: &str = "Usage: impeccable detect [options] [file-or-dir...]

Scan files for anti-patterns and quality issues.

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
                      ignore comments, or DESIGN.md
  --no-inline-ignores Do not honor in-file impeccable-disable* ignore comments
  --report-unused-ignores
                      Report inline ignore comments that waived no
                      finding. Not with --no-inline-ignores or
                      --no-config
  --no-design-system  Do not load local DESIGN.md / .impeccable/design.json context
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
  Respects .impeccable/config.json and .impeccable/config.local.json detector
  settings: detector.ignoreRules, detector.ignoreFiles, detector.ignoreValues,
  and detector.designSystem.enabled.

Inline ignores:
  In-file comments waive a finding where it lives and travel with the file:
    // impeccable-disable-next-line <rule-id>: reason
  impeccable-disable applies to the whole file; -line / -next-line are scoped.
  List one or more rule ids (comma-separated), or omit them / use * for all.
  --report-unused-ignores lists each rule in those comments that waived
  nothing, as a warning (unused-ignore) on the same findings stream. A *
  waiver is listed only when it waived no finding at all. Advisory findings
  count as a use.

Examples:
  impeccable detect src/
  impeccable detect --json .
  impeccable detect --json --changed
  impeccable detect --github src/
  impeccable detect --sarif src/
  impeccable detect --list-rules
  impeccable detect --report-unused-ignores src/
  impeccable detect --no-config src/
";

/// The summary line. `--report-unused-ignores` findings are counted on
/// their own: a stale waiver is not an anti-pattern, and a run whose only
/// findings are stale waivers should not read as one that found
/// anti-patterns. With none, this is the usual line, byte for byte.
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

/// JS `dim(text)`: ANSI dim only when stderr is a TTY.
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
                    impeccable_core::js::number_to_string(item.line)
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

/// JS: main.mjs#formatFindings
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

/// The reasons `detectCli` stops before scanning: an exit code the router
/// returns as-is.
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
    design_system_enabled: bool,
    base: ScanOptions,
    cache: DesignSystemCache,
    stdin_tty: bool,
    /// At least one requested target could not be scanned, which forces exit 1.
    had_operational_failure: bool,
    /// Local files the engine read.
    files_scanned: usize,
    /// UI files scanned (preserved until Phase 4 foundations rewrite).
    ui_files_scanned: usize,
    /// Notes recorded during scan.
    design_notes: Vec<String>,
    /// `--report-unused-ignores`: engine returned raw findings, and this
    /// run appends a warning for each waiver that matched nothing.
    report_unused_ignores: bool,
    /// Custom properties per project.
    tokens: ProjectTokens,
}

impl<'a> Ctx<'a> {
    fn report_local_scan_failure(&mut self, target: &str, message: &str) {
        self.had_operational_failure = true;
        self.io.err(&format!("Error: cannot scan {target}: {message}\n"));
    }

    fn scan_options_for(&mut self, local_path: Option<&str>) -> ScanOptions {
        let (Some(local_path), true) = (local_path, self.design_system_enabled) else {
            return self.base.clone();
        };
        match load_design_system_for_target(
            local_path,
            Some(&mut self.cache),
            &self.cwd,
            &self.home,
        ) {
            Some(ds) => ScanOptions {
                design_system: Some(ds),
                ..self.base.clone()
            },
            None => self.base.clone(),
        }
    }

    fn note_scanned(&mut self, options: &ScanOptions) {
        let Some(ds) = options.design_system.as_deref() else {
            return;
        };
        if let Some(note) = crate::design_system::declared_purple_note(ds) {
            if !self.design_notes.contains(&note) {
                self.design_notes.push(note);
            }
        }
    }

    fn detect_local_file(
        &mut self,
        file_path: &str,
        options: &ScanOptions,
    ) -> Result<(Vec<Finding>, String), EngineError> {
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
        let _ = ext_from_file_path(file_path);
        let tokens = may_need_tokens(&content).then(|| self.tokens.for_file(file_path));
        let findings = detect_text(
            &content,
            file_path,
            &TextOptions {
                profile: options.profile.as_deref(),
                design_system: options.design_system.as_deref(),
                inline_ignores: options.inline_ignores,
                rule_pack: options.rule_pack,
                tokens: tokens.as_deref(),
            },
        );
        Ok((findings, content))
    }

    fn scan_local_file(
        &mut self,
        file_path: &str,
        options: &ScanOptions,
    ) -> Result<Vec<Finding>, EngineError> {
        let (findings, content) = self.detect_local_file(file_path, options)?;
        if !self.report_unused_ignores {
            return Ok(findings);
        }
        let engine = ScanEngine::regex_for(&content, file_path);
        Ok(merge_unused_ignores(
            file_path,
            findings,
            &content,
            engine,
            options.design_system.as_deref(),
        ))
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
                    let found = self.scan_local_file(&fp, &opts)?;
                    self.note_scanned(&opts);
                    return Ok(found);
                }
            }
        }
        let opts = self.scan_options_for(None);
        let found = detect_text(
            &input,
            "<stdin>",
            &TextOptions {
                profile: opts.profile.as_deref(),
                design_system: opts.design_system.as_deref(),
                inline_ignores: opts.inline_ignores,
                rule_pack: opts.rule_pack,
                tokens: None,
            },
        );
        if self.report_unused_ignores {
            return Ok(merge_unused_ignores(
                "<stdin>",
                found,
                &input,
                ScanEngine::regex_for(&input, "<stdin>"),
                opts.design_system.as_deref(),
            ));
        }
        Ok(found)
    }
}

/// JS: main.mjs#detectCli. `args` are the argv after the `detect` verb (the
/// leading `detect` the JS strips itself is also stripped here).
pub fn run_detect(args: &[String], io: &mut Io) -> i32 {
    run_detect_with_pack(args, io, None)
}

/// A completed scan of one whole local directory.
#[derive(Debug, Clone)]
pub struct FullScan {
    /// The scanned directory, absolute.
    pub root: String,
    pub files_scanned: usize,
    pub ui_files_scanned: usize,
    /// What detect reported, after the config, ignores and `--no-advisory`.
    pub findings: Vec<Finding>,
    /// Everything that decides which findings can exist.
    pub ruleset: Vec<String>,
}

fn is_ui_file(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    [
        ".html", ".htm", ".css", ".scss", ".sass", ".less", ".jsx", ".tsx", ".vue", ".svelte",
        ".astro", ".blade.php",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

/// [`run_detect_with_pack`] that also hands back a [`FullScan`] when the run
/// was one. Output and exit code are the same either way.
pub fn run_detect_reporting(
    args: &[String],
    io: &mut Io,
    rule_pack: Option<&'static dyn impeccable_core::rule_pack::RulePack>,
    report: &mut Option<FullScan>,
) -> i32 {
    match detect_cli(args, io, rule_pack, Some(report)) {
        Ok(code) => code,
        Err(Exit(code)) => code,
    }
}

/// CLI scanning with a build-supplied rule pack.
pub fn run_detect_with_pack(
    args: &[String],
    io: &mut Io,
    rule_pack: Option<&'static dyn impeccable_core::rule_pack::RulePack>,
) -> i32 {
    match detect_cli(args, io, rule_pack, None) {
        Ok(code) => code,
        Err(Exit(code)) => code,
    }
}

fn detect_cli(
    args_in: &[String],
    io: &mut Io,
    rule_pack: Option<&'static dyn impeccable_core::rule_pack::RulePack>,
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
    if has(&args, "--gpt") || has(&args, "--gemini") {
        io.err("Note: --gpt and --gemini are deprecated and ignored. All rules run by default.\n");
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
                .map(|s| impeccable_core::js::trim(s).to_string())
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
    let design_system_enabled = config_enabled
        && !has(&args, "--no-design-system")
        && detection_config.design_system_not_disabled();
    let inline_ignores_enabled = config_enabled && !has(&args, "--no-inline-ignores");
    let report_unused_ignores = has(&args, "--report-unused-ignores");
    let base = ScanOptions {
        inline_ignores: inline_ignores_enabled && !report_unused_ignores,
        design_system: None,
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
    if args.iter().any(|a| a == "--rule" || a.starts_with("--rule=")) {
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
        match crate::changed::changed_ui_files(&cwd, &detection_config.extensions) {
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
        design_system_enabled,
        base,
        cache: DesignSystemCache::new(),
        stdin_tty,
        had_operational_failure: false,
        files_scanned: 0,
        ui_files_scanned: 0,
        design_notes: Vec::new(),
        tokens: ProjectTokens::default(),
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
            let mut ruleset: Vec<String> = impeccable_core::registry::all_antipatterns()
                .map(|ap| ap.id.to_string())
                .filter(|id| !ctx.config.ignore_rules.iter().any(|r| normalize_ignore_rule(r) == *id))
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
            let mut design_systems: Vec<String> = ctx
                .cache
                .iter()
                .filter_map(|(key, ds)| {
                    let mut ds = (**ds.as_ref()?).clone();
                    ds.source_path = None;
                    ds.sidecar_path = None;
                    ds.md_newer_than_json = false;
                    let dir = key.strip_prefix("root:").unwrap_or(key);
                    let dir = std::path::Path::new(dir)
                        .strip_prefix(&root)
                        .map(|p| p.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_else(|_| "<outside>".to_string());
                    Some(format!("design-system:{dir}={ds:?}"))
                })
                .collect();
            design_systems.sort();
            ruleset.extend(design_systems);
            ruleset.extend([
                format!("config={config_enabled}"),
                format!("inline-ignores={inline_ignores_enabled}"),
                format!("design-system={design_system_enabled}"),
                format!("no-advisory={no_advisory}"),
                format!("advisory-rules={}", ctx.config.advisory_rules.as_deref().unwrap_or("")),
                format!("ignore-files={}", serde_json::json!(files)),
                format!("ignore-values={}", serde_json::json!(values)),
                format!("extensions={}", serde_json::json!(extensions)),
            ]);
            *report = Some(FullScan {
                root,
                files_scanned: ctx.files_scanned,
                ui_files_scanned: ctx.ui_files_scanned,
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
            print_design_notes(&mut ctx, true);
        }
        return Ok(exit_code);
    }
    if json_mode {
        if !ctx.had_operational_failure {
            ctx.io.out("[]\n");
        }
    } else if sarif_mode {
        emit_sarif(&mut ctx, &all, &scopes, no_advisory);
    } else if !github_mode && !quiet_mode {
        print_design_notes(&mut ctx, false);
    }
    Ok(exit_code)
}

/// `--sarif` writes a log on every completed scan, including a clean one.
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

/// A scan large enough to ask before it starts.
const LARGE_SCAN_FILES: usize = 500;

fn print_design_notes(ctx: &mut Ctx, after_findings: bool) {
    if ctx.design_notes.is_empty() {
        return;
    }
    let lead = if after_findings { "\n" } else { "" };
    let text = ctx.design_notes.join("\n");
    ctx.io.err(&format!("{lead}{text}\n"));
}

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

fn scan_targets(
    ctx: &mut Ctx,
    paths: &[String],
    all: &mut Vec<Finding>,
) -> Result<(), Exit> {
    let _unused: BTreeSet<String> = BTreeSet::new();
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
            let files: Vec<String> = walk_dir_reporting(&resolved, &ctx.config.extensions, &mut |dir, err| {
                walk_failures.push((dir.to_string(), node_scan_error(dir, err)));
            })
            .into_iter()
            .filter(|f| !should_ignore_detection_file(f, &cwd, &ctx.config))
            .collect();
            for (dir, message) in walk_failures {
                ctx.report_local_scan_failure(&dir, &message);
            }
            if files.len() > LARGE_SCAN_FILES && ctx.stdin_tty && !ctx.json_mode && !ctx.quiet_mode && !ctx.github_mode && !ctx.sarif_mode {
                let place = if target == "." || target == "./" { "this folder".to_string() } else { target.to_string() };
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
            let mut unreadable_files: Vec<String> = Vec::new();
            let mut read_failures: Vec<(String, String)> = Vec::new();
            let graph = build_import_graph_reporting(&files, &mut |file, err| {
                unreadable_files.push(file.to_string());
                read_failures.push((file.to_string(), node_scan_error(file, err)));
            });
            for (file, message) in read_failures {
                ctx.report_local_scan_failure(&file, &message);
            }
            let mut imported_by_map: Vec<(String, Vec<String>)> = Vec::new();
            for (importer, imports) in &graph {
                for imported in imports {
                    if let Some(slot) = imported_by_map.iter_mut().find(|(k, _)| k == imported) {
                        if !slot.1.contains(importer) {
                            slot.1.push(importer.clone());
                        }
                    } else {
                        imported_by_map.push((imported.clone(), vec![importer.clone()]));
                    }
                }
            }
            for file in &files {
                if unreadable_files.contains(file) {
                    continue;
                }
                let opts = ctx.scan_options_for(Some(file));
                let mut file_findings = match ctx.scan_local_file(file, &opts) {
                    Ok(f) => {
                        ctx.note_scanned(&opts);
                        ctx.files_scanned += 1;
                        if is_ui_file(file) {
                            ctx.ui_files_scanned += 1;
                        }
                        f
                    }
                    Err(e) => {
                        let message = e.message.clone();
                        ctx.report_local_scan_failure(file, &message);
                        continue;
                    }
                };
                if let Some((_, importers)) = imported_by_map.iter().find(|(k, _)| k == file) {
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
        } else if stat.is_file() {
            let cwd = ctx.cwd.clone();
            if should_ignore_detection_file(&resolved, &cwd, &ctx.config) {
                continue;
            }
            let opts = ctx.scan_options_for(Some(&resolved));
            match ctx.scan_local_file(&resolved, &opts) {
                Ok(f) => {
                    ctx.note_scanned(&opts);
                    all.extend(f)
                }
                Err(e) => {
                    let message = e.message.clone();
                    ctx.report_local_scan_failure(target, &message);
                }
            }
        }
    }
    Ok(())
}

/// JS `confirm(question)`: readline on a TTY stdin, prompt to stderr.
fn confirm(io: &mut Io, question: &str) -> bool {
    io.err(&format!("{question} [Y/n] "));
    let _ = io.stderr.flush();
    let mut answer = String::new();
    let _ = std::io::stdin().read_line(&mut answer);
    let a = impeccable_core::js::trim(&answer);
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

#[cfg(test)]
mod design_note_tests {
    use super::*;

    fn run(dir: &std::path::Path, target: &str) -> (i32, String) {
        let (mut io, captured) = Io::captured_reader(
            Box::new(std::io::empty()),
            dir.to_path_buf(),
            std::collections::HashMap::new(),
        );
        let code = run_detect(&[target.to_string()], &mut io);
        let err = String::from_utf8(captured.stderr.borrow().clone()).unwrap();
        (code, err)
    }

    #[test]
    fn the_purple_note_follows_only_a_scan_that_ran() {
        let dir = std::env::temp_dir().join(format!("impeccable-design-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("DESIGN.md"), "---\ncolors:\n  primary: \"#5c2d91\"\n---\n# Design\n").unwrap();
        std::fs::write(dir.join("page.css"), "body { color: #111; }\n").unwrap();
        let page = dir.join("page.css").to_string_lossy().into_owned();

        let (code, err) = run(&dir, "missing.css");
        assert_eq!(code, 1, "{err}");
        assert!(!err.contains("check is off"), "{err}");

        let (_, err) = run(&dir, &page);
        assert!(err.contains("purple/violet check is off"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
