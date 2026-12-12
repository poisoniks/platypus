//! `detect --changed` scans the backend files git reports as changed: tracked
//! files modified against HEAD and untracked files git does not ignore,
//! under cwd, as if each had been passed as a file argument.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

use platypus_common::Io;
use platypus_detect::cli::run_detect;

/// A backend line every scan flags (`swallowed-error`), so the files a scan read
/// show up in its findings.
const FLAGGED: &str = "export function f() { try { return 1; } catch (e) {} }\n";

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("platypus-changed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// git isolated from the user's config: no signing, hooks, or fsmonitor.
fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
        ])
        .args([
            "-c",
            "user.email=test@example.com",
            "-c",
            "user.name=Test",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

fn run(cwd: &Path, flags: &[&str]) -> (i32, String, String) {
    let mut args: Vec<String> = flags.iter().map(|s| s.to_string()).collect();
    args.insert(0, "--no-architecture".into());
    let (mut io, cap) = Io::captured("", cwd.to_path_buf(), HashMap::new());
    let code = run_detect(&args, &mut io);
    let out = String::from_utf8(cap.stdout.borrow().clone()).unwrap();
    let err = String::from_utf8(cap.stderr.borrow().clone()).unwrap();
    (code, out, err)
}

fn files(root: &Path, json: &str) -> BTreeSet<String> {
    let root = std::fs::canonicalize(root).unwrap();
    let v: serde_json::Value = serde_json::from_str(json).unwrap();
    v.as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let file = PathBuf::from(f["file"].as_str().unwrap());
            let file = std::fs::canonicalize(&file).unwrap_or(file);
            file.strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

fn repo(name: &str) -> PathBuf {
    let dir = tmp(name);
    write(&dir, "src/clean.ts", FLAGGED);
    write(&dir, "src/modified.ts", "export const m = 1;\n");
    write(&dir, "src/staged.js", "export const s = 1;\n");
    write(&dir, "src/deleted.ts", FLAGGED);
    write(&dir, "src/old-name.ts", FLAGGED);
    write(&dir, "app/api/orders.ts", "export const p = 1;\n");
    write(&dir, ".gitignore", "ignored/\n");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "init"]);
    write(&dir, "src/modified.ts", FLAGGED);
    write(&dir, "src/staged.js", FLAGGED);
    git(&dir, &["add", "src/staged.js"]);
    std::fs::remove_file(dir.join("src/deleted.ts")).unwrap();
    git(&dir, &["mv", "src/old-name.ts", "src/new-name.ts"]);
    write(
        &dir,
        "src/untracked.py",
        "def f():\n    try:\n        return 1\n    except Exception:\n        pass\n",
    );
    write(&dir, "src/notes.md", "try {} catch (e) {}\n");
    write(&dir, "src/orders.test.ts", FLAGGED);
    write(&dir, ".env", "STRIPE_SECRET_KEY=live-payment-secret-000011112222\n");
    write(&dir, "ignored/gitignored.ts", FLAGGED);
    write(&dir, "src/bundle.min.js", FLAGGED);
    write(&dir, "node_modules/pkg/x.ts", FLAGGED);
    write(&dir, "app/api/orders.ts", FLAGGED);
    dir
}

#[test]
fn scans_exactly_the_changed_backend_files() {
    let dir = repo("scan");
    let (code, out, err) = run(&dir, &["--json", "--changed"]);
    assert_eq!(code, 2, "{err}");
    let want: BTreeSet<String> = [
        "app/api/orders.ts",
        "src/modified.ts",
        "src/new-name.ts",
        "src/staged.js",
        "src/untracked.py",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(files(&dir, &out), want);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn output_matches_the_same_files_passed_as_arguments() {
    let dir = repo("same");
    let (_, changed, _) = run(&dir, &["--json", "--changed"]);
    let (_, explicit, _) = run(
        &dir,
        &[
            "--json",
            "app/api/orders.ts",
            "src/modified.ts",
            "src/new-name.ts",
            "src/staged.js",
            "src/untracked.py",
        ],
    );
    assert_eq!(changed, explicit);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_subdirectory_scans_only_its_own_changes() {
    let dir = repo("subdir");
    let (code, out, err) = run(&dir.join("app/api"), &["--json", "--changed"]);
    assert_eq!(code, 2, "{err}");
    assert_eq!(
        files(&dir, &out),
        BTreeSet::from(["app/api/orders.ts".to_string()])
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn honors_ignore_files_config() {
    let dir = repo("ignorefiles");
    write(
        &dir,
        ".platypus/config.json",
        r#"{ "detector": { "ignoreFiles": ["app/**"] } }"#,
    );
    let (_, out, _) = run(&dir, &["--json", "--changed"]);
    let got = files(&dir, &out);
    assert!(!got.contains("app/api/orders.ts"), "{got:?}");
    assert!(got.contains("src/modified.ts"), "{got:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_clean_tree_is_a_clean_scan() {
    let dir = tmp("clean");
    write(&dir, "src/a.ts", FLAGGED);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "init"]);
    // A changed file that is not backend code does not count.
    write(&dir, "README.md", "notes\n");
    assert_eq!(
        run(&dir, &["--json", "--changed"]),
        (0, "[]\n".into(), String::new())
    );
    assert_eq!(
        run(&dir, &["--changed"]),
        (0, String::new(), "No changed files to scan.\n".into())
    );
    assert_eq!(
        run(&dir, &["--quiet", "--changed"]),
        (0, String::new(), String::new())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn outside_a_git_work_tree_exits_1() {
    let dir = tmp("norepo");
    write(&dir, "a.ts", FLAGGED);
    let inside = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(&dir)
        .output()
        .unwrap();
    if inside.status.success() {
        eprintln!("skipping: the temp dir is inside a git work tree");
        return;
    }
    let (code, out, err) = run(&dir, &["--json", "--changed"]);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(
        err.starts_with("Error: --changed reads the changed files from git"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn takes_no_targets() {
    let dir = repo("targets");
    let (code, out, err) = run(&dir, &["--changed", "src"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(
        err,
        "Error: --changed scans the files git reports as changed and takes no targets\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
