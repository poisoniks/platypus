//! `platypus architecture-compact`: a long `ARCHITECTURE.md` proposed as its short map.
//!
//! It proposes; it never writes on its own. Without `--write` it prints the compact
//! `ARCHITECTURE.md` it would write and what it saves. With `--write`, the whole
//! original moves to `.platypus/architecture-full.md` (never over an existing one)
//! and `ARCHITECTURE.md` becomes the map: the frontmatter verbatim, then the map
//! `context` already carries, pointing at the original for any section's detail.

use crate::architecture_map::{self, MAP_BUDGET};
use crate::context::load_context;
use crate::jsp;
use crate::target_args::parse_target_options;
use crate::util::safe_read;
use platypus_common::Io;

/// Where the original goes, relative to `ARCHITECTURE.md`'s directory.
pub const ARCHIVE: &str = ".platypus/architecture-full.md";

fn usage() -> &'static str {
    "Usage: platypus architecture-compact [--write] [--target <path>]\n\n\
Propose ARCHITECTURE.md as its short map: the frontmatter as it is, then the\n\
guardrails, conventions and files it names. Prints the proposal and what it\n\
saves; writes nothing.\n\n\
  --write          Write it: the original moves to .platypus/architecture-full.md\n\
                   (never over an existing one), and ARCHITECTURE.md becomes the map.\n\
                   Pass it only after the person has agreed to the proposal.\n\
  --target <path>  Select a workspace in a monorepo."
}

fn split_frontmatter(arch: &str) -> (&str, &str) {
    let mut lines = arch.split_inclusive('\n');
    if lines.next().map(str::trim) != Some("---") {
        return ("", arch);
    }
    let mut cut = arch.split_inclusive('\n').next().map_or(0, str::len);
    for line in lines {
        cut += line.len();
        if line.trim() == "---" {
            return (&arch[..cut], &arch[cut..]);
        }
    }
    ("", arch)
}

fn without_comments(frontmatter: &str) -> String {
    static KEY_VALUE: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| {
        regex::Regex::new(r#"^(\s*[A-Za-z0-9_-]+:\s*(?:"[^"]*"|'[^']*'|[^"'#\s][^"'#]*?)?)\s+#.*$"#).unwrap()
    });
    static BLOCK_START: once_cell::sync::Lazy<regex::Regex> =
        once_cell::sync::Lazy::new(|| regex::Regex::new(r"^(\s*)[A-Za-z0-9_-]+:\s*[|>][+-]?[0-9]?\s*(?:#.*)?$").unwrap());
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut out = String::with_capacity(frontmatter.len());
    let mut block: Option<usize> = None;
    for line in frontmatter.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if let Some(at) = block {
            if bare.trim().is_empty() || indent(bare) > at {
                out.push_str(line);
                continue;
            }
            block = None;
        }
        if let Some(c) = BLOCK_START.captures(bare) {
            block = Some(c.get(1).map_or(0, |m| m.as_str().len()));
            out.push_str(line);
            continue;
        }
        if bare.trim_start().starts_with('#') {
            continue;
        }
        let kept = KEY_VALUE.captures(bare).map_or(bare, |c| c.get(1).map_or(bare, |m| m.as_str()));
        out.push_str(kept.trim_end());
        out.push('\n');
    }
    out
}

/// The compact `ARCHITECTURE.md` for `arch`, whose directory is `dir`.
pub fn propose(arch: &str, dir: &std::path::Path) -> String {
    let (frontmatter, body) = split_frontmatter(arch);
    let title = body.lines().find_map(|l| l.strip_prefix("# ")).map(str::trim).unwrap_or("Architecture");
    let map = architecture_map::map(arch, dir, ARCHIVE);
    let frontmatter = without_comments(frontmatter);
    let mut out = String::new();
    out.push_str(&frontmatter);
    if !frontmatter.is_empty() && !frontmatter.ends_with("\n\n") {
        out.push('\n');
    }
    out.push_str(&format!("# {title}\n\n{}\n{map}\n", architecture_map::MAP_MARKER));
    out
}

/// An `ARCHITECTURE.md` longer than the map `context` carries in its place (doctor only).
pub fn check_sprawl(arch: Option<&str>, arch_path: Option<&str>, cwd: &str) -> Vec<crate::staleness::Finding> {
    let (Some(arch), Some(rel)) = (arch, arch_path) else { return vec![] };
    if split_frontmatter(arch).1.lines().any(|line| line.trim() == architecture_map::MAP_MARKER) {
        let path = jsp::resolve(cwd, &[rel]);
        let archive = std::path::Path::new(&path).parent().unwrap_or(std::path::Path::new(cwd)).join(ARCHIVE);
        if safe_read(&archive.to_string_lossy()).is_some() {
            return vec![];
        }
        return vec![crate::staleness::finding(
            "architecture-archive-missing",
            "ARCHITECTURE.md",
            Some(rel.to_string()),
            "mention",
            format!("{rel} is a compact map, but its full document at {ARCHIVE} beside it could not be read."),
            format!("Restore {ARCHIVE} beside {rel} from the original architecture document; do not compact the map again."),
        )];
    }
    if arch.trim().len() <= MAP_BUDGET {
        return vec![];
    }
    vec![crate::staleness::finding(
        "architecture-md-sprawl",
        "ARCHITECTURE.md",
        Some(rel.to_string()),
        "route",
        format!("{rel} is {} bytes, so `context` carries a map of it and agents read the whole file only for detail.", arch.len()),
        "Run `platypus architecture-compact` to see ARCHITECTURE.md as its map and what that saves; show the person, and add `--write` only once they agree (the original moves to .platypus/architecture-full.md).".to_string(),
    )]
}

pub(crate) fn context_for(args: &[String], cwd: &str, env: &crate::util::Env) -> Result<crate::context::Ctx, String> {
    let mut target = parse_target_options(args, true)?;
    if let Some(t) = target.target_path.as_deref() {
        target.target_path = Some(crate::context::resolve_target_path(cwd, t, env));
    }
    Ok(load_context(cwd, &target, env))
}

pub fn run(args: &[String], io: &mut Io) -> i32 {
    let mut write = false;
    let mut passthrough = Vec::new();
    for a in args {
        match a.as_str() {
            "--write" => write = true,
            "--help" | "-h" => {
                io.out(&format!("{}\n", usage()));
                return 0;
            }
            _ => passthrough.push(a.clone()),
        }
    }
    let again = if passthrough.is_empty() { String::new() } else { format!(" {}", passthrough.join(" ")) };
    let cwd = io.cwd.to_string_lossy().into_owned();
    let ctx = match context_for(&passthrough, &cwd, &io.env) {
        Ok(c) => c,
        Err(msg) => {
            io.err(&format!("{msg}\n"));
            return 1;
        }
    };
    let Some(rel) = ctx.architecture_path.clone() else {
        io.out("No ARCHITECTURE.md here. `/platypus document` writes one from the code.\n");
        return 0;
    };
    let path = jsp::resolve(&cwd, &[&rel]);
    let Some(arch) = safe_read(&path) else {
        io.err(&format!("Could not read {rel}.\n"));
        return 1;
    };
    if arch.trim().len() <= MAP_BUDGET {
        io.out(&format!("{rel} is already short ({} bytes): it is carried whole, with nothing to compact.\n", arch.len()));
        return 0;
    }
    let dir = std::path::Path::new(&path).parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let proposal = propose(&arch, &dir);
    let (before, after) = (arch.len(), proposal.len());
    if !write {
        io.out(&format!(
            "{proposal}\n---\n{rel}: {before} bytes now, {after} as the map (saves {} bytes, about {} tokens each time it is read).\n\
The original would move to {ARCHIVE}, where the map points for any section's detail.\n\
Show this to the person; write it with `platypus architecture-compact{again} --write` only once they agree.\n",
            before - after.min(before),
            (before - after.min(before)) / 4
        ));
        return 0;
    }
    let archive = dir.join(ARCHIVE);
    if std::fs::symlink_metadata(&archive).is_ok() {
        io.err(&format!("{} already exists: nothing written. Move it aside first.\n", archive.display()));
        return 1;
    }
    let fresh = |p: &std::path::Path, body: &str| -> std::io::Result<()> {
        use std::io::Write;
        std::fs::OpenOptions::new().write(true).create_new(true).open(p)?.write_all(body.as_bytes())
    };
    let tmp = dir.join(format!(".ARCHITECTURE.md.compact-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    let written = std::fs::create_dir_all(archive.parent().unwrap_or(&dir))
        .and_then(|_| fresh(&archive, &arch))
        .and_then(|_| fresh(&tmp, &proposal))
        .and_then(|_| std::fs::rename(&tmp, &path).inspect_err(|_| { let _ = std::fs::remove_file(&tmp); }));
    match written {
        Ok(()) => {
            io.out(&format!("{rel} is now its map ({after} bytes); the original is in {ARCHIVE}.\n"));
            0
        }
        Err(e) => {
            io.err(&format!("Nothing changed in {rel}: {e}\n"));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_frontmatter_as_written_and_points_the_map_at_the_original() {
        let arch = "---\nname: Demo\n# A comment, not the title.\ntopology: monolith\n---\n\n# Demo Architecture\n\n**The Timeout Rule.** Every outbound call sets a 5s timeout. More words.\n\n## Architectural Do's and Don'ts\n\n- Don't leak stack traces in HTTP errors.\n";
        let out = propose(arch, std::path::Path::new("."));
        assert!(out.starts_with("---\nname: Demo\ntopology: monolith\n---\n"), "{out}");
        assert!(out.contains("\n# Demo Architecture\n") && !out.contains("A comment"), "{out}");
        assert!(out.contains("The Timeout Rule. Every outbound call sets a 5s timeout."), "{out}");
        assert!(out.contains("Don't leak stack traces in HTTP errors"), "{out}");
        assert!(out.contains(&format!("Full: {ARCHIVE}")), "{out}");
    }

    #[test]
    fn a_marker_in_frontmatter_does_not_hide_an_uncompacted_document() {
        let arch = format!("---\nnote: |\n  {}\n---\n\n# Architecture\n{}", architecture_map::MAP_MARKER, "Long history. ".repeat(200));
        let findings = check_sprawl(Some(&arch), Some("ARCHITECTURE.md"), ".");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].id, "architecture-md-sprawl");
        assert!(check_sprawl(Some("# Short"), Some("ARCHITECTURE.md"), ".").is_empty());
    }
}
