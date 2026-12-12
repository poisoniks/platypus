//! Data-driven fixture TDD harness for all 30 v1 backend anti-pattern rules
//! under `tests/fixtures/antipatterns/<rule-id>/`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use platypus_common::Io;
use platypus_core::registry::ANTIPATTERNS;
use platypus_detect::architecture::{load_architecture_at, ArchitectureCache};
use platypus_detect::cli::run_detect;
use platypus_detect::detect_text::{detect_text, TextOptions};
use serde_json::Value;

fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/fixtures/antipatterns")
}

fn collect_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            out.extend(collect_files(&p));
        } else {
            out.push(p);
        }
    }
    out
}

fn parse_expected_lines(content: &str, rule_id: &str) -> Vec<usize> {
    let needle = format!("expect: {rule_id}");
    content
        .lines()
        .enumerate()
        .filter_map(|(idx, line)| {
            if line.contains(&needle) {
                Some(idx + 1)
            } else {
                None
            }
        })
        .collect()
}

fn is_flag_fixture(rule_dir: &Path, file: &Path) -> bool {
    let rel = file
        .strip_prefix(rule_dir)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/");
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    name.starts_with("should-flag") || rel.starts_with("should-flag/") || rel.contains("/should-flag/")
}

fn is_pass_fixture(rule_dir: &Path, file: &Path) -> bool {
    let rel = file
        .strip_prefix(rule_dir)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/");
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    name.starts_with("should-pass") || rel.starts_with("should-pass/") || rel.contains("/should-pass/")
}

fn run_dir_scan(dir: &Path, rule_id: &str) -> Vec<(String, usize)> {
    let args = vec![
        "--no-config".to_string(),
        "--json".to_string(),
        "--scope".to_string(),
        platypus_core::registry::get_antipattern(rule_id)
            .map(|r| r.category.to_string())
            .unwrap_or_default(),
        ".".to_string(),
    ];
    let (mut io, cap) = Io::captured("", dir.to_path_buf(), HashMap::new());
    let code = run_detect(&args, &mut io);
    let stdout = String::from_utf8(cap.stdout.borrow().clone()).unwrap();
    let stderr = String::from_utf8(cap.stderr.borrow().clone()).unwrap();
    assert!(
        code == 0 || code == 2,
        "dir scan failed for {rule_id} in {}: code={code} stderr={stderr}",
        dir.display()
    );
    let arr: Vec<Value> = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("invalid JSON for {rule_id}: {e}\n{stdout}"));
    let canon_root = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    arr.into_iter()
        .filter(|v| v["antipattern"].as_str() == Some(rule_id))
        .map(|v| {
            let raw_file = PathBuf::from(v["file"].as_str().unwrap_or(""));
            let canon_file = std::fs::canonicalize(&raw_file).unwrap_or(raw_file);
            let rel = canon_file
                .strip_prefix(&canon_root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| v["file"].as_str().unwrap_or("").replace('\\', "/"));
            let line = v["line"].as_f64().unwrap_or(0.0) as usize;
            (rel, line)
        })
        .collect()
}

#[test]
fn every_rule_has_fixtures_and_matches_expectations() {
    let root = fixtures_root();
    assert!(root.is_dir(), "missing fixture root {}", root.display());

    for rule in ANTIPATTERNS {
        let rule_dir = root.join(rule.id);
        assert!(
            rule_dir.is_dir(),
            "rule `{}` has no fixture directory at {}",
            rule.id,
            rule_dir.display()
        );

        let files = collect_files(&rule_dir);
        let flag_files: Vec<&PathBuf> = files.iter().filter(|f| is_flag_fixture(&rule_dir, f)).collect();
        let pass_files: Vec<&PathBuf> = files.iter().filter(|f| is_pass_fixture(&rule_dir, f)).collect();
        assert!(
            !flag_files.is_empty(),
            "rule `{}` has no should-flag fixtures",
            rule.id
        );
        assert!(
            !pass_files.is_empty(),
            "rule `{}` has no should-pass fixtures",
            rule.id
        );

        if matches!(rule.id, "circular-module-import" | "missing-health-probe") {
            let flag_dir = rule_dir.join("should-flag");
            let mut expected: BTreeMap<String, Vec<usize>> = BTreeMap::new();
            for f in &flag_files {
                let rel = f
                    .strip_prefix(&flag_dir)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let text = std::fs::read_to_string(f).unwrap();
                let lines = parse_expected_lines(&text, rule.id);
                if !lines.is_empty() {
                    expected.insert(rel, lines);
                }
            }
            assert!(
                !expected.is_empty(),
                "rule `{}` should-flag dir has no `expect: {}` annotations",
                rule.id,
                rule.id
            );
            let actual = run_dir_scan(&flag_dir, rule.id);
            let mut actual_map: BTreeMap<String, Vec<usize>> = BTreeMap::new();
            for (rel, line) in actual {
                actual_map.entry(rel).or_default().push(line);
            }
            for lines in actual_map.values_mut() {
                lines.sort_unstable();
                lines.dedup();
            }
            assert_eq!(
                actual_map, expected,
                "directory findings mismatch for `{}`",
                rule.id
            );

            let pass_dir = rule_dir.join("should-pass");
            let pass_actual = run_dir_scan(&pass_dir, rule.id);
            assert!(
                pass_actual.is_empty(),
                "rule `{}` flagged should-pass dir: {pass_actual:?}",
                rule.id
            );
            continue;
        }

        let arch = load_architecture_at(&rule_dir.to_string_lossy());
        let mut _cache = ArchitectureCache::new();

        for file in flag_files {
            let text = std::fs::read_to_string(file).unwrap();
            let expected = parse_expected_lines(&text, rule.id);
            assert!(
                !expected.is_empty(),
                "{} has no `expect: {}` annotations",
                file.display(),
                rule.id
            );
            let rel = file
                .strip_prefix(&rule_dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let findings = detect_text(
                &text,
                &rel,
                &TextOptions {
                    inline_ignores: true,
                    architecture: arch.as_ref(),
                    ..Default::default()
                },
            );
            let actual: BTreeSet<usize> = findings
                .iter()
                .filter(|f| f.antipattern == rule.id)
                .map(|f| f.line as usize)
                .collect();
            let expected_set: BTreeSet<usize> = expected.into_iter().collect();
            assert_eq!(
                actual,
                expected_set,
                "finding line mismatch for `{}` in {}",
                rule.id,
                file.display()
            );
        }

        for file in pass_files {
            let text = std::fs::read_to_string(file).unwrap();
            let rel = file
                .strip_prefix(&rule_dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let findings = detect_text(
                &text,
                &rel,
                &TextOptions {
                    inline_ignores: true,
                    architecture: arch.as_ref(),
                    ..Default::default()
                },
            );
            let spurious: Vec<_> = findings
                .iter()
                .filter(|f| f.antipattern == rule.id)
                .collect();
            assert!(
                spurious.is_empty(),
                "spurious `{}` finding(s) in {}: {spurious:#?}",
                rule.id,
                file.display()
            );
        }
    }
}
