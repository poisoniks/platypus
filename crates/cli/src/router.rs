use crate::font_render;
use crate::VERSION;
use impeccable_common::Io;

/// Build-time composition of native scan hooks.
pub type InstalledPack =
    impeccable_core::rule_pack::RulePackSet<dyn impeccable_html::StaticRulePack>;

fn buffers_storage_json(args: &[String]) -> bool {
    if !args.iter().any(|a| matches!(a.as_str(), "--json" | "-json"))
        || args.iter().any(|a| a == "--stream")
    {
        return false;
    }
    matches!(
        args.first().map(String::as_str),
        Some("critique-storage" | "audit-storage")
    ) && args.get(1).is_some_and(|a| a == "write")
}

/// Route a CLI invocation using this build's hooks. Callers own stream flushing
/// and process exit; registry registration is process-wide and idempotent.
pub fn run(args: &[String], io: &mut Io, pack: InstalledPack) -> i32 {
    if buffers_storage_json(args) {
        let (mut capture, cap) = Io::captured("", io.cwd.clone(), io.env.clone());
        std::mem::swap(&mut io.stdout, &mut capture.stdout);
        let code = run_inner(args, io, pack);
        std::mem::swap(&mut io.stdout, &mut capture.stdout);
        let out = cap.stdout.borrow();
        let value = serde_json::from_slice::<serde_json::Value>(&out).or_else(|e| {
            if code == 0 {
                let text = String::from_utf8_lossy(&out);
                let text = text.trim();
                Ok(match text.strip_prefix("REPORTS OFF:") {
                    Some(_) => serde_json::json!({"saved": false, "reportsOff": true, "message": text}),
                    None => serde_json::json!({"path": text}),
                })
            } else {
                Err(e)
            }
        });
        if let Ok(value) = value {
            io.out(&format!("{}\n", serde_json::to_string_pretty(&value).unwrap()));
        } else {
            io.out(&String::from_utf8_lossy(&out));
        }
        return code;
    }
    run_inner(args, io, pack)
}

fn run_inner(args: &[String], io: &mut Io, pack: InstalledPack) -> i32 {
    pack.install();
    let html = impeccable_html::StaticHtmlEngine {
        static_rule_pack: pack.static_rule_pack,
    };
    let engines = impeccable_detect::Engines {
        html: &html,
        url: Some(url_engine()),
    };
    // cli/bin/cli.js dispatch: help / version / detect / ignores / skills verbs
    let Some(verb) = args.first().map(String::as_str) else {
        io.out(&root_usage());
        return 0;
    };
    let rest = &args[1..];
    match verb {
        "--help" | "-h" => {
            io.out(&root_usage());
            0
        }
        "--version" | "-v" => {
            let cwd = io.cwd.to_string_lossy().into_owned();
            let version = impeccable_context::context_cli::installed_skill_version(&io.env, &cwd)
                .unwrap_or_else(|| format!("{VERSION}+engine"));
            io.out(&format!("{version}\n"));
            0
        }
        // Launcher handshake: a cheap discriminator so the launchers can tell
        // this engine apart from older CLI builds. Kept out of --help on purpose.
        "engine-probe" => {
            io.out(&format!("impeccable-engine {VERSION}\n"));
            0
        }
        "motion-capture" => impeccable_browser::motion::run(rest, io),
        "detect" => detect(rest, io, &engines, pack.rule_pack),
        "foundations" => crate::foundations::run(rest, io, &engines, pack.rule_pack),
        "ignores" | "ignore" => impeccable_detect::run_ignores(rest, io),
        "skills" => impeccable_skills::run(rest, io),
        "walkthrough" => crate::walkthrough::run(rest, io),
        "agents" => impeccable_agents::run(rest, io),
        "install" | "update" | "help" | "link" | "check" => impeccable_skills::run(args, io),
        // skill scripts
        "context" => impeccable_hook::run_context(rest, io),
        "pin" => impeccable_context::run_pin(rest, io),
        "detect-csp" => impeccable_context::run_detect_csp(rest, io),
        "palette" => impeccable_context::run_palette(rest, io),
        "surface-brief" => impeccable_context::run_surface_brief(rest, io),
        "critique-storage" => {
            impeccable_context::critique_storage::run_with_saved(rest, io, &mut |_| {})
        }
        "audit-storage" => {
            impeccable_context::critique_storage::run_audit_with_saved(rest, io, &mut |_| {})
        }
        "embed-prompt" => impeccable_context::run_embed_prompt(rest, io),
        "signals" | "context-signals" => impeccable_context::run_signals(rest, io),
        "doctor" => impeccable_context::run_doctor(rest, io),
        "design-compact" => impeccable_context::run_design_compact(rest, io),
        "design-lookup" => impeccable_context::run_design_lookup(rest, io),
        "font-fetch" => impeccable_context::run_font_fetch(rest, io),
        "concept-seed" => impeccable_context::run_concept_seed(rest, io),
        "telemetry" => impeccable_context::run_telemetry(rest, io),
        "generate-image" => impeccable_context::run_generate_image(rest, io),
        "serve-question" => impeccable_context::run_serve_question(rest, io),
        "component-review" => impeccable_context::component_review::run_with_capturer(
            rest,
            io,
            Some(&mut crate::component_capture::NativeComponentCapturer),
        ),
        // comp-fidelity verbs (crates/comp-verbs over crates/comp)
        "first-viewport" => crate::first_viewport::run(rest, io),
        "shot" => crate::shot::run(rest, io),
        "measure" => crate::measure::run(rest, io),
        "comp-spec" => impeccable_comp_verbs::run_comp_spec(rest, io),
        "comp-diff" => impeccable_comp_verbs::run_comp_diff(rest, io),
        "font-match" => {
            let mut renderer = font_render::CdpFontRenderer::from_process_env();
            impeccable_comp_verbs::run_font_match(rest, io, &mut renderer)
        }
        "capture-server" => match crate::capture_service::serve(rest) {
            Ok(()) => 0,
            Err(e) => {
                io.err(&format!("Native capture service: {e}\n"));
                1
            }
        },
        "build-phase" => {
            let organic = |html: &str| -> Vec<(Option<String>, String)> {
                impeccable_core::checks::css_scan::scan_css_text_for_organic_clip_path(html)
                    .into_iter()
                    .map(|f| (f.selector, f.snippet))
                    .collect()
            };
            match crate::capture_service::RemoteEntryRenderer::from_env(&io.env) {
                Ok(Some(renderer)) => impeccable_comp_verbs::build_phase::run_with_renderer(
                    rest,
                    io,
                    &organic,
                    Some(&renderer),
                ),
                Ok(None) => {
                    let renderer = crate::reviewed_entry::ReviewedEntryRenderer::local(
                        &io.cwd,
                        io.home().as_deref(),
                    );
                    impeccable_comp_verbs::build_phase::run_with_renderer(
                        rest,
                        io,
                        &organic,
                        Some(&renderer),
                    )
                }
                Err(e) => {
                    io.err(&format!("Native capture service: {e}\n"));
                    1
                }
            }
        }
        "hook" => impeccable_hook::run_hook_with_pack(rest, io, engines.html, pack.rule_pack),
        "hook-before-edit" => {
            impeccable_hook::run_hook_before_edit_with_pack(rest, io, engines.html, pack.rule_pack)
        }
        "hooks" | "hook-admin" => impeccable_hook::run_hook_admin(rest, io),
        v if v.starts_with("live") => impeccable_live::run(v, rest, io),
        // `npx impeccable src/` shorthand: a path-shaped, flag, URL, or existing
        // first arg is a detect target (cli.js looksLikeDetectTarget).
        v if impeccable_detect::looks_like_detect_target(v, &io.cwd.to_string_lossy()) => {
            detect(args, io, &engines, pack.rule_pack)
        }
        "init" => {
            io.err(impeccable_detect::INIT_MESSAGE);
            1
        }
        other => {
            io.err(&format!(
                "Unknown command: \"{other}\"\n\nTo see a list of supported commands, run:\n  impeccable --help\n"
            ));
            1
        }
    }
}

fn detect(
    args: &[String],
    io: &mut Io,
    engines: &impeccable_detect::Engines,
    rule_pack: Option<&'static dyn impeccable_core::rule_pack::RulePack>,
) -> i32 {
    let wants_help = args.iter().any(|a| a == "--help");
    if !wants_help {
        if args.iter().any(|a| a == "--fix") {
            return impeccable_distill::run_detect_fix(args, io);
        }
        if args.iter().any(|a| a == "--write") {
            io.err("Error: --write requires --fix\n");
            return 1;
        }
        if args
            .iter()
            .any(|a| a == "--rule" || a.starts_with("--rule="))
        {
            io.err("Error: --rule requires --fix\n");
            return 1;
        }
    }
    impeccable_detect::cli::run_detect_with_pack(args, io, engines, rule_pack)
}

/// Whether this invocation is a scan verb (`detect`, its path shorthand, and the hooks).
pub fn is_scan(args: &[String], io: &Io) -> bool {
    if args.iter().any(|a| a == "--before" || a == "--kept") {
        return false;
    }
    match args.first().map(String::as_str) {
        Some("detect" | "hook" | "hook-before-edit") => true,
        Some(v) if !KNOWN_VERBS.contains(&v) && !v.starts_with("live") => {
            impeccable_detect::looks_like_detect_target(v, &io.cwd.to_string_lossy())
        }
        _ => false,
    }
}

/// The named verbs `run` matches before the detect shorthand (other than the
/// scan verbs), so a same-named path in the working directory never makes
/// one of them a scan.
const KNOWN_VERBS: &[&str] = &[
    "--help",
    "-h",
    "--version",
    "-v",
    "engine-probe",
    "motion-capture",
    "ignores",
    "ignore",
    "foundations",
    "agents",
    "walkthrough",
    "skills",
    "help",
    "install",
    "link",
    "update",
    "check",
    "context",
    "pin",
    "detect-csp",
    "palette",
    "surface-brief",
    "critique-storage",
    "audit-storage",
    "embed-prompt",
    "signals",
    "context-signals",
    "doctor",
    "design-compact",
    "design-lookup",
    "font-fetch",
    "concept-seed",
    "telemetry",
    "generate-image",
    "serve-question",
    "component-review",
    "first-viewport",
    "shot",
    "measure",
    "comp-spec",
    "comp-diff",
    "font-match",
    "capture-server",
    "build-phase",
    "hooks",
    "hook-admin",
    "init",
];

// --- browser engine (crates/browser) -------------------------------------
/// The URL engine, built once from the process environment (browser
/// discovery reads `IMPECCABLE_BROWSER` / `PUPPETEER_EXECUTABLE_PATH` /
/// `CHROME_PATH`, sandbox flags read `CI`).
fn url_engine() -> &'static impeccable_browser::BrowserEngine {
    static ENGINE: std::sync::OnceLock<impeccable_browser::BrowserEngine> =
        std::sync::OnceLock::new();
    ENGINE.get_or_init(impeccable_browser::BrowserEngine::from_process_env)
}
// -------------------------------------------------------------------------

#[cfg(test)]
mod verb_tests {
    #[test]
    fn every_named_verb_is_known_or_a_scan() {
        let src = include_str!("router.rs");
        let body = &src[src.find("pub fn run(").unwrap()..src.find("pub fn is_scan(").unwrap()];
        let mut named = Vec::new();
        for line in body.lines() {
            let line = line.trim_start();
            let Some((arm, _)) = line.split_once("=>") else {
                continue;
            };
            if !arm.starts_with('"') {
                continue;
            }
            named.extend(
                arm.split('|')
                    .map(|v| v.trim().trim_matches('"').to_string()),
            );
        }
        assert!(named.len() > 25, "parsed {named:?}");
        let scans = ["detect", "hook", "hook-before-edit"];
        let missing: Vec<_> = named
            .iter()
            .filter(|v| !scans.contains(&v.as_str()) && !super::KNOWN_VERBS.contains(&v.as_str()))
            .collect();
        assert!(
            missing.is_empty(),
            "verbs run handles but KNOWN_VERBS lacks: {missing:?}"
        );
    }

    #[test]
    fn the_wiring_check_is_not_a_scan() {
        let (io, _) = impeccable_common::Io::captured("", std::env::temp_dir(), Default::default());
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(super::is_scan(&args(&["detect", "page.html"]), &io));
        assert!(!super::is_scan(&args(&["detect", "--before", "page.html"]), &io));
        assert!(!super::is_scan(&args(&["detect", "--kept", "--json", "page.html"]), &io));
        assert!(!super::is_scan(&args(&["--kept", "page.html"]), &io));
    }
}

#[cfg(test)]
mod receipt_tests {
    use super::*;

    fn temp_home(label: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("imp-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn report_json_with_reports_off_names_no_path() {
        let root = temp_home("receipt-off");
        std::fs::create_dir_all(root.join(".impeccable")).unwrap();
        std::fs::write(root.join(".impeccable/config.json"), r#"{"reports":{"enabled":false}}"#).unwrap();
        std::fs::write(root.join("body.md"), "Report").unwrap();
        let mut env = std::collections::HashMap::from([
            ("IMPECCABLE_HOME".into(), root.to_string_lossy().into_owned()),
        ]);
        env.insert("IMPECCABLE_CRITIQUE_META".into(), r#"{"target":"Home","total_score":24,"max_score":40,"p0_count":0,"p1_count":0}"#.into());
        let (mut io, cap) = Io::captured("", root.clone(), env);
        let body = root.join("body.md").to_string_lossy().into_owned();
        let args = ["critique-storage", "write", "home", body.as_str(), "--json"].map(str::to_owned);
        assert_eq!(run(&args, &mut io, InstalledPack::NONE), 0);
        let output: serde_json::Value = serde_json::from_slice(&cap.stdout.borrow()).unwrap();
        assert_eq!(output["reportsOff"], true, "{output}");
        assert!(output.get("path").is_none(), "{output}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn streaming_live_commands_are_never_buffered() {
        let (_io, _) = Io::captured("", std::env::temp_dir(), Default::default());
        for verb in ["live-poll", "live-server", "live-generate", "serve-question", "hook"] {
            for flags in [vec!["--json"], vec!["--stream", "--json"]] {
                let args = std::iter::once(verb).chain(flags).map(str::to_owned).collect::<Vec<_>>();
                assert!(!buffers_storage_json(&args), "{args:?}");
            }
        }
        assert!(buffers_storage_json(&["critique-storage".into(), "write".into(), "--json".into()]));
    }

    #[test]
    fn local_report_json_does_not_require_an_upload() {
        let home = temp_home("local-report-json");
        let body = home.join("body.md");
        std::fs::write(&body, "Report").unwrap();
        for verb in ["critique-storage", "audit-storage"] {
            for opted_out in [false, true] {
                let mut env = std::collections::HashMap::from([
                    ("IMPECCABLE_HOME".into(), home.to_string_lossy().into_owned()),
                ]);
                if opted_out { env.insert("DO_NOT_TRACK".into(), "1".into()); }
                let (mut io, cap) = Io::captured("", home.clone(), env);
                let args = [verb, "write", "home", body.to_str().unwrap(), "--json"].map(str::to_owned);
                assert_eq!(run(&args, &mut io, InstalledPack::NONE), 0);
                let value: serde_json::Value = serde_json::from_slice(&cap.stdout.borrow()).unwrap();
                assert!(std::path::Path::new(value["path"].as_str().unwrap()).is_file());
                assert_eq!(value.as_object().unwrap().len(), 1);
                assert!(cap.stderr.borrow().is_empty());
            }
        }
        std::fs::remove_dir_all(home).unwrap();
    }
}

fn root_usage() -> String {
    impeccable_detect::ROOT_USAGE.to_string()
}
