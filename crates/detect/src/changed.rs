//! `platypus detect --changed`: the backend files git reports as changed in
//! the working tree, so an agent with no hook can run the detector over its
//! own work without listing files from memory.

use std::process::{Command, Stdio};

use crate::config::ExtensionEntry;
use crate::file_system::{
    has_scannable_extension_with, is_generated_path, HIDDEN_SOURCE_DIRS, SKIP_DIRS,
};
use crate::jsp;

/// Not inside a git work tree, or git could not run.
pub const NOT_A_REPO: &str = "Error: --changed reads the changed files from git, and this directory is not inside a git work tree. Pass the files or directories to scan instead.\n";

/// The exit status for [`NOT_A_REPO`]: an operational failure.
pub const NOT_A_REPO_EXIT: i32 = 1;

fn git(cwd: &str, args: &[&str]) -> Option<Vec<u8>> {
    let mut cmd = Command::new("git");
    cmd.arg("--no-optional-locks")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    platypus_common::proc::hide_window(&mut cmd);
    let out = cmd.output().ok()?;
    out.status.success().then_some(out.stdout)
}

/// The changed backend files under `cwd`, relative to it, sorted by path.
/// `None` when `cwd` is not inside a git work tree.
pub fn changed_backend_files(cwd: &str, extensions: &[ExtensionEntry]) -> Option<Vec<String>> {
    let prefix = git(cwd, &["rev-parse", "--is-inside-work-tree", "--show-prefix"])?;
    let prefix = String::from_utf8_lossy(&prefix).into_owned();
    let mut lines = prefix.lines();
    if lines.next() != Some("true") {
        return None;
    }
    let prefix = lines.next().unwrap_or("").to_string();
    let status = git(
        cwd,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--",
            ".",
        ],
    )?;
    let status = String::from_utf8_lossy(&status).into_owned();
    let mut fields = status.split('\0');
    let mut out: Vec<String> = Vec::new();
    while let Some(entry) = fields.next() {
        if entry.len() < 4 {
            continue;
        }
        let (code, path) = entry.split_at(3);
        let code = code.as_bytes();
        if matches!(code[0], b'R' | b'C') || matches!(code[1], b'R' | b'C') {
            fields.next();
        }
        let Some(rel) = path.strip_prefix(prefix.as_str()) else {
            continue;
        };
        if keep(rel, cwd, extensions) && !out.iter().any(|p| p == rel) {
            out.push(rel.to_string());
        }
    }
    out.sort();
    Some(out)
}

fn keep(rel: &str, cwd: &str, extensions: &[ExtensionEntry]) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    let Some((name, dirs)) = parts.split_last() else {
        return false;
    };
    let skipped_dir = dirs.iter().any(|d| {
        SKIP_DIRS.contains(d) || (d.starts_with('.') && !HIDDEN_SOURCE_DIRS.contains(d))
    });
    if skipped_dir || !has_scannable_extension_with(name, extensions) {
        return false;
    }
    if is_generated_path(&format!("/{rel}")) {
        return false;
    }
    std::fs::metadata(jsp::resolve(cwd, &[rel]))
        .map(|m| m.is_file())
        .unwrap_or(false)
}
