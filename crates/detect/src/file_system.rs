//! Directory walker and import graph for `impeccable detect`.

use once_cell::sync::Lazy;
use regex::Regex;

use crate::config::{match_configured_extension, ExtensionEntry};
use crate::jsp;
use crate::util::{ANY, WS};

/// JS `SKIP_DIRS`.
pub const SKIP_DIRS: &[&str] = &["node_modules", "dist", "build", "__pycache__"];
/// JS `HIDDEN_SOURCE_DIRS`.
pub const HIDDEN_SOURCE_DIRS: &[&str] = &[".vitepress", ".vuepress", ".storybook"];
/// JS `SCANNABLE_EXTENSIONS` (insertion order matters for `resolveImport`).
pub const SCANNABLE_EXTENSIONS: &[&str] = &[
    ".html",
    ".htm",
    ".css",
    ".scss",
    ".sass",
    ".less",
    ".jsx",
    ".tsx",
    ".js",
    ".ts",
    ".mjs",
    ".cjs",
    ".vue",
    ".svelte",
    ".astro",
    ".blade.php",
];

/// JS: file-system.mjs#hasScannableExtension
pub fn has_scannable_extension(filename: &str) -> bool {
    has_scannable_extension_with(filename, &[])
}

/// Built-in scannable extensions plus configured suffix matches (#822).
pub fn has_scannable_extension_with(filename: &str, extra_exts: &[ExtensionEntry]) -> bool {
    let lower = impeccable_core::js::to_lower_case(filename);
    if SCANNABLE_EXTENSIONS.contains(&jsp::extname(&lower).as_str()) {
        return true;
    }
    for ext in SCANNABLE_EXTENSIONS {
        if ext[1..].contains('.') && lower.ends_with(ext) {
            return true;
        }
    }
    match_configured_extension(filename, extra_exts).is_some()
}

// JS: GENERATED_PATH (case-insensitive). Build output, declaration files,
// minified bundles, lockfiles and Impeccable's own throwaway files under
// .impeccable/: the hook and `detect --changed` skip them.
static GENERATED_PATH_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(?:\.generated\.[a-z]+$|\.d\.ts$|\.min\.[a-z]+$|[/\\]node_modules[/\\]|[/\\]generated[/\\]|[/\\](?:dist|build|out|\.next|\.cache|coverage|\.impeccable)[/\\]|[/\\]?[^/\\]+\.lock(?:\.json)?$)").unwrap()
});

pub fn is_generated_path(p: &str) -> bool {
    GENERATED_PATH_RE.is_match(p)
}

/// JS: file-system.mjs#walkDir. Files in `readdirSync` order (the OS order,
/// which Node does not sort either), recursive; an unreadable dir yields [].
pub fn walk_dir(dir: &str) -> Vec<String> {
    walk_dir_reporting(dir, &[], &mut |_, _| {})
}

/// JS: file-system.mjs#walkDir(dir, onReadError). An unreadable directory is
/// reported and skipped rather than silently yielding nothing (#711).
pub fn walk_dir_reporting(
    dir: &str,
    extra_exts: &[ExtensionEntry],
    on_read_error: &mut dyn FnMut(&str, &std::io::Error),
) -> Vec<String> {
    let mut files = Vec::new();
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => {
            on_read_error(dir, &e);
            return files;
        }
    };
    let mut entries: Vec<(String, bool)> = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        entries.push((name, is_dir));
    }
    entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    for (name, is_dir) in entries {
        if SKIP_DIRS.contains(&name.as_str()) {
            continue;
        }
        if is_dir && name.starts_with('.') && !HIDDEN_SOURCE_DIRS.contains(&name.as_str()) {
            continue;
        }
        let full = jsp::join(&[dir, &name]);
        if is_dir {
            files.extend(walk_dir_reporting(&full, extra_exts, on_read_error));
        } else if has_scannable_extension_with(&name, extra_exts) {
            files.push(full);
        }
    }
    files
}

// ─── Import graph ────────────────────────────────────────────────────────────

static IMPORT_SPECIFIER_PATTERNS: Lazy<Vec<Regex>> = Lazy::new(|| {
    vec![
        Regex::new(&format!(
            r#"import{WS}+(?:{ANY}*?from{WS}+)?['"]([^'"]+)['"]"#
        ))
        .unwrap(),
        Regex::new(&format!(
            r#"@import{WS}+(?:url\({WS}*)?['"]?([^'");{WS_CHARS}]+)['"]?{WS}*\)?"#,
            WS_CHARS = impeccable_core::js::WS_CHARS
        ))
        .unwrap(),
        Regex::new(&format!(r#"@(?:use|forward){WS}+['"]([^'"]+)['"]"#)).unwrap(),
    ]
});

/// JS: file-system.mjs#resolveImport
pub fn resolve_import(specifier: &str, from_dir: &str, file_set: &[String]) -> Option<String> {
    if !(specifier.starts_with('.') || specifier.starts_with('/')) {
        return None;
    }
    let base = jsp::resolve(from_dir, &[specifier]);
    if file_set.iter().any(|f| *f == base) {
        return Some(base);
    }
    for ext in SCANNABLE_EXTENSIONS {
        let with_ext = format!("{base}{ext}");
        if file_set.iter().any(|f| *f == with_ext) {
            return Some(with_ext);
        }
    }
    for ext in SCANNABLE_EXTENSIONS {
        let index_file = jsp::join(&[&base, &format!("index{ext}")]);
        if file_set.iter().any(|f| *f == index_file) {
            return Some(index_file);
        }
    }
    None
}

/// JS: file-system.mjs#buildImportGraph. `(file, imports)` pairs in file
/// order; each import list is insertion-ordered and deduplicated (JS `Set`).
pub fn build_import_graph(files: &[String]) -> Vec<(String, Vec<String>)> {
    build_import_graph_reporting(files, &mut |_, _| {})
}

/// JS: file-system.mjs#buildImportGraph(files, onReadError). A file that
/// cannot be read is reported and left out of the graph; the caller skips it
/// for the scan too (#711).
pub fn build_import_graph_reporting(
    files: &[String],
    on_read_error: &mut dyn FnMut(&str, &std::io::Error),
) -> Vec<(String, Vec<String>)> {
    let mut graph = Vec::new();
    for file in files {
        let bytes = match std::fs::read(file) {
            Ok(c) => c,
            Err(e) => {
                on_read_error(file, &e);
                continue;
            }
        };
        let content = String::from_utf8_lossy(&bytes);
        let dir = jsp::dirname(file);
        let mut imports: Vec<String> = Vec::new();
        for pattern in IMPORT_SPECIFIER_PATTERNS.iter() {
            for m in pattern.captures_iter(&content) {
                if let Some(resolved) = resolve_import(&m[1], &dir, files) {
                    if !imports.contains(&resolved) {
                        imports.push(resolved);
                    }
                }
            }
        }
        graph.push((file.clone(), imports));
    }
    graph
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions() {
        assert!(has_scannable_extension("a.blade.php"));
        assert!(has_scannable_extension("A.HTML"));
        assert!(!has_scannable_extension("a.php"));
        let entry = |ext: &str, engine: &str| ExtensionEntry {
            ext: ext.to_string(),
            engine: engine.to_string(),
        };
        let erb = vec![entry(".html.erb", "text")];
        assert!(!has_scannable_extension("first.html.erb"));
        assert!(has_scannable_extension_with("first.html.erb", &erb));
        assert!(has_scannable_extension_with("A.HTML.ERB", &erb));
        assert!(!has_scannable_extension_with("notes.txt", &erb));
    }

    #[test]
    fn imports() {
        let root = if cfg!(windows) { "C:\\p" } else { "/p" };
        let a = jsp::join(&[root, "a.tsx"]);
        let b_index = jsp::join(&[root, "b", "index.css"]);
        let files = vec![a.clone(), b_index.clone()];
        assert_eq!(resolve_import("./a", root, &files).as_deref(), Some(a.as_str()));
        assert_eq!(resolve_import("./b", root, &files).as_deref(), Some(b_index.as_str()));
        assert_eq!(resolve_import("react", root, &files), None);
    }
}
