//! `platypus detect --report-unused-ignores` reports inline waivers that
//! matched nothing, on the same findings stream as every other rule.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use platypus_common::Io;
use platypus_detect::cli::run_detect;
use platypus_detect::unused_ignores::{UNUSED_IGNORE_ID, UNUSED_IGNORE_NAME};
use serde_json::Value;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unused-ignores")
}

fn run_in(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let (mut io, cap) = Io::captured("", dir.to_path_buf(), HashMap::new());
    let code = run_detect(&argv, &mut io);
    let out = String::from_utf8(cap.stdout.borrow().clone()).unwrap();
    let err = String::from_utf8(cap.stderr.borrow().clone()).unwrap();
    (code, out, err)
}

fn run(args: &[&str]) -> (i32, String, String) {
    run_in(&fixture_dir(), args)
}

fn json_findings(out: &str) -> Vec<Value> {
    serde_json::from_str(out.trim_end()).unwrap_or_else(|e| panic!("{e}: {out}"))
}

fn snippets(findings: &[Value]) -> Vec<&str> {
    findings
        .iter()
        .map(|f| f["snippet"].as_str().unwrap_or(""))
        .collect()
}

#[test]
fn stale_line_and_next_line_are_reported_and_the_live_ones_are_not() {
    let (code, out, err) = run(&[
        "--no-architecture",
        "--json",
        "--report-unused-ignores",
        "service.ts",
    ]);
    assert_eq!(code, 2, "{err}{out}");
    assert!(err.is_empty(), "{err}");
    let findings = json_findings(&out);
    assert!(findings
        .iter()
        .all(|f| f["antipattern"] == UNUSED_IGNORE_ID));
    assert_eq!(
        snippets(&findings),
        vec![
            "platypus-disable-line swallowed-error",
            "platypus-disable-next-line swallowed-error",
        ]
    );
    assert_eq!(findings[0]["line"], 2);
    assert_eq!(findings[1]["line"], 4);
    assert_eq!(findings[0]["severity"], "warning");
    assert!(findings[0].get("advisory").is_none());
    assert!(findings[0]["name"] == UNUSED_IGNORE_NAME);
    assert!(!out.contains("raw-sql-interpolation"));
}

#[test]
fn text_quiet_and_github_carry_the_same_finding() {
    let (code, out, err) = run(&["--no-architecture", "--report-unused-ignores", "service.ts"]);
    assert_eq!(code, 2, "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("service.ts"));
    assert!(err.contains("  line 2: [unused-ignore] platypus-disable-line swallowed-error\n"));
    assert!(err.contains("  line 4: [unused-ignore] platypus-disable-next-line swallowed-error\n"));
    assert!(err.contains("\n2 unused inline ignores found.\n"));
    assert!(!err.contains("raw-sql-interpolation"));

    let (code, out, err) = run(&[
        "--no-architecture",
        "--quiet",
        "--report-unused-ignores",
        "service.ts",
    ]);
    assert_eq!(code, 2, "{err}");
    assert!(out.is_empty(), "{out}");
    assert_eq!(err, "2 unused inline ignores found.\n");

    let (code, out, err) = run(&[
        "--no-architecture",
        "--github",
        "--report-unused-ignores",
        "service.ts",
    ]);
    assert_eq!(code, 2, "{err}");
    assert!(err.is_empty(), "{err}");
    assert!(out.contains(&format!(
        "::warning file=service.ts,line=2,title={UNUSED_IGNORE_NAME}::[unused-ignore] platypus-disable-line swallowed-error%0A"
    )));
    assert!(out.contains("line=4,"));
    assert!(out.ends_with('\n'));
}

#[test]
fn file_level_star_is_unused_when_the_file_is_clean() {
    let (code, out, err) = run(&[
        "--no-architecture",
        "--json",
        "--report-unused-ignores",
        "quiet.ts",
    ]);
    assert_eq!(code, 2, "{err}{out}");
    let findings = json_findings(&out);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["snippet"], "platypus-disable *");
    assert_eq!(findings[0]["line"], 1);
    assert_eq!(findings[0]["antipattern"], UNUSED_IGNORE_ID);
}

#[test]
fn a_live_waiver_on_its_own_is_silent() {
    let dir = std::env::temp_dir().join(format!("platypus-unused-live-{}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("handler.ts"),
        "// platypus-disable-next-line swallowed-error: intentional fallback\ntry { foo(); } catch {}\n",
    )
    .unwrap();
    let (code, out, err) = run_in(
        &dir,
        &[
            "--no-architecture",
            "--json",
            "--report-unused-ignores",
            "handler.ts",
        ],
    );
    assert_eq!(code, 0, "{err}{out}");
    assert_eq!(out, "[]\n");
    assert!(err.is_empty(), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn without_the_flag_a_stale_waiver_stays_silent() {
    let (code, out, err) = run(&["--no-architecture", "--json", "service.ts"]);
    assert_eq!(code, 0, "{err}{out}");
    assert_eq!(out, "[]\n");
    assert!(!err.contains("unused-ignore"));
    assert!(!out.contains("unused-ignore"));
}

#[test]
fn scope_still_reports_unused_ignores() {
    let (code, out, err) = run(&[
        "--no-architecture",
        "--json",
        "--scope",
        "security",
        "--report-unused-ignores",
        "service.ts",
    ]);
    assert_eq!(code, 2, "{err}{out}");
    let findings = json_findings(&out);
    assert_eq!(snippets(&findings).len(), 2);
    assert!(findings
        .iter()
        .all(|f| f["antipattern"] == UNUSED_IGNORE_ID));
}

#[test]
fn conflicts_with_disabled_inline_ignores() {
    for args in [
        &[
            "--report-unused-ignores",
            "--no-inline-ignores",
            "service.ts",
        ][..],
        &["--report-unused-ignores", "--no-config", "service.ts"][..],
    ] {
        let (code, out, err) = run(args);
        assert_eq!(code, 1, "{args:?} {err}");
        assert!(out.is_empty(), "{out}");
        assert_eq!(
            err,
            "Error: --report-unused-ignores needs inline ignores enabled\n"
        );
    }
}

#[test]
fn help_wins_and_lists_the_flag() {
    let (code, out, err) = run(&["--report-unused-ignores", "--no-config", "--help"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.is_empty(), "{err}");
    assert!(out.contains("--report-unused-ignores"));
    assert!(out.contains("unused-ignore"));
    assert!(!out.contains("Error:"));
}

#[test]
fn list_rules_does_not_grow_a_synthetic_rule() {
    let (code, out, err) = run(&["--list-rules", "--quiet", "--report-unused-ignores"]);
    assert_eq!(code, 0, "{err}");
    assert!(!out.lines().any(|line| line == "unused-ignore"), "{out}");
}

#[test]
fn sql_file_reports_stale_sql_waiver_and_ignores_non_sql_waiver() {
    let (code, out, err) = run_in(
        &fixture_dir(),
        &[
            "--no-architecture",
            "--json",
            "--report-unused-ignores",
            "migration.sql",
        ],
    );
    assert_eq!(code, 0, "{err}{out}");
    assert_eq!(out, "[]\n");
}

#[test]
fn backend_engine_rule_ids_name_every_rule_the_engine_reports() {
    use platypus_detect::detect_text::{backend_engine_rule_ids, detect_text, TextOptions};
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut stack = vec![root];
    let mut scanned = 0;
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            let file = path.to_string_lossy().into_owned();
            let ids = backend_engine_rule_ids(&file, None);
            let options = TextOptions::default();
            for found in detect_text(&content, &file, &options) {
                assert!(
                    ids.contains(&found.antipattern.as_str()),
                    "{file} reports {} but backend_engine_rule_ids does not list it",
                    found.antipattern
                );
            }
            scanned += 1;
        }
    }
    assert!(scanned > 0, "no fixtures scanned");
}

#[test]
fn full_scan_report_leaves_unused_ignores_out() {
    let dir = std::env::temp_dir().join(format!("platypus-unused-health-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(fixture_dir().join("service.ts"), dir.join("service.ts")).unwrap();
    let scan = |args: &[&str]| {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let (mut io, cap) = Io::captured("", dir.clone(), HashMap::new());
        let mut report = None;
        let code = platypus_detect::cli::run_detect_reporting(
            &argv,
            &mut io,
            None,
            &mut report,
        );
        let out = String::from_utf8(cap.stdout.borrow().clone()).unwrap();
        (code, out, report.expect("a whole-directory scan"))
    };
    let (code, out, with_flag) = scan(&[
        "--no-architecture",
        "--json",
        "--report-unused-ignores",
        ".",
    ]);
    let (_, _, without) = scan(&["--no-architecture", "--json", "."]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 2, "{out}");
    assert!(json_findings(&out)
        .iter()
        .any(|f| f["antipattern"] == UNUSED_IGNORE_ID));
    assert!(with_flag
        .findings
        .iter()
        .all(|f| f.antipattern != UNUSED_IGNORE_ID));
    assert_eq!(with_flag.findings.len(), without.findings.len());
    assert_eq!(with_flag.ruleset, without.ruleset);
}
