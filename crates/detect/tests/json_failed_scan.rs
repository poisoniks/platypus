//! `--json` prints `[]` only for a scan that ran: a target that could not be
//! scanned leaves stdout empty, so the run cannot read as zero findings.

use std::collections::HashMap;

use platypus_common::Io;
use platypus_detect::cli::run_detect;

fn run(dir: &std::path::Path, targets: &[&str]) -> (i32, String) {
    let args: Vec<String> = ["--no-config", "--no-architecture", "--json"]
        .iter()
        .chain(targets)
        .map(|s| s.to_string())
        .collect();
    let (mut io, cap) = Io::captured("", dir.to_path_buf(), HashMap::new());
    let code = run_detect(&args, &mut io);
    let out = String::from_utf8(cap.stdout.borrow().clone()).unwrap();
    (code, out)
}

#[test]
fn failed_json_scan_prints_no_findings_array() {
    let dir = std::env::temp_dir().join(format!("platypus-json-failed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("clean.ts"), "export const ok = 1;\n").unwrap();
    std::fs::write(
        dir.join("bad.ts"),
        "export function f() { try { return 1; } catch (e) {} }\n",
    )
    .unwrap();

    assert_eq!(run(&dir, &["clean.ts"]), (0, "[]\n".to_string()));
    assert_eq!(run(&dir, &["missing.ts"]), (1, String::new()));
    assert_eq!(run(&dir, &["clean.ts", "missing.ts"]), (1, String::new()));

    let (code, out) = run(&dir, &["bad.ts", "missing.ts"]);
    assert_eq!(code, 1);
    let findings: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(!findings.as_array().unwrap().is_empty(), "{out}");

    std::fs::remove_dir_all(&dir).unwrap();
}
