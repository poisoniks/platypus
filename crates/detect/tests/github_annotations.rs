//! `platypus detect --github` writes Actions workflow commands and skips
//! the human-readable findings stream.

use std::collections::HashMap;
use std::path::Path;

use platypus_common::Io;
use platypus_core::findings::{finding, Finding};
use platypus_core::registry::Antipattern;
use platypus_core::rule_pack::RulePack;
use platypus_detect::cli::run_detect_with_pack;

#[derive(Debug)]
struct CannedPack;
static PACK: CannedPack = CannedPack;

impl RulePack for CannedPack {
    fn registry(&self) -> &'static [Antipattern] {
        &[]
    }

    fn check_text(&self, content: &str, file_path: &str, _ext: &str) -> Vec<Finding> {
        let mut out = Vec::new();
        for tag in content.lines() {
            if let Some(rest) = tag.strip_prefix("// canned:") {
                let spec = rest.trim();
                let mut parts = spec.splitn(3, '|');
                let id = parts.next().unwrap_or("");
                let snip = parts.next().unwrap_or("");
                let line: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                out.push(finding(id, file_path, snip, line));
            }
        }
        out
    }
}

fn run_with(
    dir: &Path,
    args: &[&str],
    pack: Option<&'static dyn RulePack>,
    env: HashMap<String, String>,
) -> (i32, String, String) {
    let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let (mut io, cap) = Io::captured("", dir.to_path_buf(), env);
    let code = run_detect_with_pack(&argv, &mut io, pack);
    let out = String::from_utf8(cap.stdout.borrow().clone()).unwrap();
    let err = String::from_utf8(cap.stderr.borrow().clone()).unwrap();
    (code, out, err)
}

fn stage_service_with(dir: &Path, tags: &[&str]) {
    std::fs::create_dir_all(dir).unwrap();
    let mut body = tags
        .iter()
        .map(|t| format!("// canned:{t}\n"))
        .collect::<String>();
    if body.is_empty() {
        body.push_str("export const ok = 1;\n");
    }
    std::fs::write(dir.join("orders.ts"), body).unwrap();
}

fn stage_service(dir: &Path) {
    stage_service_with(dir, &[]);
}

#[test]
fn github_writes_annotations_to_stdout() {
    let dir = std::env::temp_dir().join(format!("platypus-gh-ann-{}", std::process::id()));
    stage_service_with(&dir, &["swallowed-error|catch (e) {}|1"]);
    let (code, out, err) = run_with(
        &dir,
        &["--no-config", "--github", "orders.ts"],
        Some(&PACK),
        HashMap::new(),
    );
    assert_eq!(code, 2, "{err}");
    assert!(err.is_empty(), "{err}");
    assert!(out.starts_with(
        "::warning file=orders.ts,line=1,title=Swallowed exception or rejected promise::"
    ));
    assert!(out.contains("[swallowed-error] catch (e) {}%0A"));
    assert!(out.ends_with('\n'));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn github_conflicts_with_json() {
    let dir = std::env::temp_dir().join(format!("platypus-gh-json-{}", std::process::id()));
    stage_service(&dir);
    let (code, out, err) = run_with(
        &dir,
        &["--github", "--json", "orders.ts"],
        None,
        HashMap::new(),
    );
    assert_eq!(code, 1);
    assert!(out.is_empty(), "{out}");
    assert_eq!(err, "Error: --github cannot be used with --json\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn github_help_wins() {
    let (code, out, err) = run_with(
        Path::new("/tmp"),
        &["--github", "--help"],
        None,
        HashMap::new(),
    );
    assert_eq!(code, 0, "{err}");
    assert!(err.is_empty(), "{err}");
    assert!(out.starts_with("Usage: platypus detect"));
    assert!(out.contains("--github"));
    assert!(!out.contains("::warning"));
}

#[test]
fn github_quiet_still_annotates() {
    let dir = std::env::temp_dir().join(format!("platypus-gh-quiet-{}", std::process::id()));
    stage_service_with(&dir, &["swallowed-error|snip|4"]);
    let (code, out, err) = run_with(
        &dir,
        &["--no-config", "--github", "--quiet", "orders.ts"],
        Some(&PACK),
        HashMap::new(),
    );
    assert_eq!(code, 2, "{err}");
    assert!(err.is_empty(), "{err}");
    assert!(out.contains("::warning file=orders.ts,line=4,"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn github_no_advisory_drops_notices() {
    let dir = std::env::temp_dir().join(format!("platypus-gh-adv-{}", std::process::id()));
    stage_service_with(
        &dir,
        &[
            "swallowed-error|primary|1",
            "unstructured-console-log|console.log|2",
        ],
    );
    let (code, out, err) = run_with(
        &dir,
        &["--no-config", "--github", "--no-advisory", "orders.ts"],
        Some(&PACK),
        HashMap::new(),
    );
    assert_eq!(code, 2, "{err}");
    assert!(out.contains("::warning "));
    assert!(!out.contains("::notice "));
    assert!(!out.contains("unstructured-console-log"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn github_advisory_is_notice_and_does_not_fail() {
    let dir = std::env::temp_dir().join(format!("platypus-gh-notice-{}", std::process::id()));
    stage_service_with(&dir, &["unstructured-console-log|console.log|2"]);
    let (code, out, err) = run_with(
        &dir,
        &["--no-config", "--github", "orders.ts"],
        Some(&PACK),
        HashMap::new(),
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with(
        "::notice file=orders.ts,line=2,title=Unstructured console.log or print in backend code::"
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn github_error_severity_is_an_error_annotation() {
    let dir = std::env::temp_dir().join(format!("platypus-gh-err-{}", std::process::id()));
    stage_service_with(&dir, &["raw-sql-interpolation|SELECT * FROM u|9"]);
    let (code, out, err) = run_with(
        &dir,
        &["--no-config", "--github", "orders.ts"],
        Some(&PACK),
        HashMap::new(),
    );
    assert_eq!(code, 2, "{err}");
    assert!(out.starts_with(
        "::error file=orders.ts,line=9,title=Raw SQL string interpolation::"
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn github_clean_scan_is_silent() {
    let dir = std::env::temp_dir().join(format!("platypus-gh-clean-{}", std::process::id()));
    stage_service(&dir);
    let (code, out, err) = run_with(
        &dir,
        &["--no-config", "--github", "orders.ts"],
        None,
        HashMap::new(),
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.is_empty(), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn github_workspace_relativizes_nested_cwd() {
    let dir = std::env::temp_dir().join(format!("platypus-gh-ws-{}", std::process::id()));
    let nested = dir.join("packages").join("api");
    stage_service_with(&nested, &["swallowed-error|snip|1"]);
    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.to_string_lossy().into_owned(),
    );
    let (code, out, err) = run_with(
        &nested,
        &["--no-config", "--github", "orders.ts"],
        Some(&PACK),
        env,
    );
    assert_eq!(code, 2, "{err}");
    assert!(out.contains("file=packages/api/orders.ts"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn github_conflicts_with_list_rules() {
    let dir = std::env::temp_dir().join(format!("platypus-gh-list-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for args in [
        &["--list-rules", "--github"][..],
        &["--list-rules", "--github", "--json"][..],
    ] {
        let (code, out, err) = run_with(&dir, args, None, HashMap::new());
        assert_eq!(code, 1, "{args:?}");
        assert!(out.is_empty(), "{out}");
        assert_eq!(
            err,
            "Error: --github annotates scan findings and cannot be used with --list-rules\n"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

fn run_tty(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let (mut io, cap) = Io::captured("", dir.to_path_buf(), HashMap::new());
    io.stdin_is_tty = true;
    let code = run_detect_with_pack(&argv, &mut io, None);
    let out = String::from_utf8(cap.stdout.borrow().clone()).unwrap();
    let err = String::from_utf8(cap.stderr.borrow().clone()).unwrap();
    (code, out, err)
}

fn stage_many(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("platypus-gh-many-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..501 {
        std::fs::write(dir.join(format!("f{i}.ts")), "export const x = 1;\n").unwrap();
    }
    dir
}

#[test]
fn github_skips_the_large_scan_prompt() {
    let dir = stage_many("gh");
    let (code, _out, err) = run_tty(&dir, &["--no-config", "--github", "."]);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("Found 501 files"), "{err}");
    assert!(!err.contains("Continue?"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}
