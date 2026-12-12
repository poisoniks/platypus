//! Directory walker, backend target filtering, and AST import graph for
//! `platypus detect`.

use once_cell::sync::Lazy;
use platypus_core::ast::extract_imports;
use platypus_core::lang::{basename_lower, classify_file, ext_lower, FileKind};
use regex::Regex;

use crate::config::{match_configured_extension, ExtensionEntry};
use crate::jsp;

/// Directories skipped during recursive directory walks and `--changed` scans.
pub const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "dist",
    "build",
    "__pycache__",
    ".venv",
    "venv",
    "target",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".tox",
    "coverage",
    "__tests__",
];

/// Hidden source directories traversed during walks.
pub const HIDDEN_SOURCE_DIRS: &[&str] = &[];

/// Code/module extensions used when resolving relative imports.
pub const RESOLVABLE_CODE_EXTS: &[&str] = &[
    ".ts", ".mts", ".cts", ".js", ".mjs", ".cjs", ".py",
];

/// `.env*` template filenames scanned during directory walks (live `.env` /
/// `.env.local` are skipped on walks so real credentials are never echoed,
/// while still scanned if passed explicitly as CLI file targets).
pub fn is_env_template_basename(base_lower: &str) -> bool {
    matches!(
        base_lower,
        ".env.example" | ".env.sample" | ".env.template" | ".env.defaults" | ".env.dist"
    )
}

/// True when `filename` looks like a standard backend test file that should be
/// skipped on directory walks (unless explicitly passed as a target).
pub fn is_test_filename(filename: &str) -> bool {
    let base = basename_lower(filename);
    if base.contains(".test.") || base.contains(".spec.") {
        return true;
    }
    if base.ends_with(".py") && (base.starts_with("test_") || base.ends_with("_test.py")) {
        return true;
    }
    false
}

/// Built-in scannable backend files (used during directory walks and `--changed`).
pub fn has_scannable_extension(filename: &str) -> bool {
    has_scannable_extension_with(filename, &[])
}

/// Built-in backend target check plus configured `detector.extensions`.
/// Skips test files and non-template `.env*` files during walks.
pub fn has_scannable_extension_with(filename: &str, extra_exts: &[ExtensionEntry]) -> bool {
    if is_test_filename(filename) {
        return false;
    }
    let kind = classify_file(filename);
    match kind {
        FileKind::Unknown => match_configured_extension(filename, extra_exts).is_some(),
        FileKind::EnvFile => is_env_template_basename(&basename_lower(filename)),
        _ => true,
    }
}

/// Generated output, type declarations, minified assets, lockfiles, and `.platypus/`.
static GENERATED_PATH_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(?:\.generated\.[a-z]+$|\.d\.ts$|\.min\.[a-z]+$|[/\\]node_modules[/\\]|[/\\]generated[/\\]|[/\\](?:dist|build|out|\.next|\.cache|coverage|\.platypus|\.venv|venv|target)[/\\]|[/\\]?[^/\\]+\.lock(?:\.json)?$)").unwrap()
});

pub fn is_generated_path(p: &str) -> bool {
    GENERATED_PATH_RE.is_match(p)
}

/// Directory walk collecting all scannable backend files under `dir`.
pub fn walk_dir(dir: &str) -> Vec<String> {
    walk_dir_reporting(dir, &[], &mut |_, _| {})
}

/// Directory walk reporting unreadable directories via `on_read_error`.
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

/// Resolve a relative JS/TS or Python import specifier against `file_set`.
pub fn resolve_import(specifier: &str, from_file: &str, file_set: &[String]) -> Option<String> {
    let from_dir = jsp::dirname(from_file);
    let is_py = ext_lower(from_file) == ".py";

    if is_py {
        // Handle Python relative imports (`from .b import x`, `from ..pkg.c import y`)
        let dots = specifier.bytes().take_while(|b| *b == b'.').count();
        if dots > 0 {
            let mut dir = from_dir.clone();
            for _ in 1..dots {
                dir = jsp::dirname(&dir);
            }
            let rest = &specifier[dots..];
            let rel_path = rest.replace('.', "/");
            let base = if rel_path.is_empty() {
                dir
            } else {
                jsp::resolve(&dir, &[&rel_path])
            };
            let py_file = format!("{base}.py");
            if let Some(found) = file_set.iter().find(|f| *f == &py_file) {
                return Some(found.clone());
            }
            let init_file = jsp::join(&[&base, "__init__.py"]);
            if let Some(found) = file_set.iter().find(|f| *f == &init_file) {
                return Some(found.clone());
            }
            return None;
        }
        // Absolute package import within scanned tree (e.g. `app.repo`)
        let rel_path = specifier.replace('.', "/");
        for candidate in file_set {
            let norm = jsp::to_posix(candidate);
            if norm.ends_with(&format!("/{rel_path}.py"))
                || norm.ends_with(&format!("/{rel_path}/__init__.py"))
            {
                return Some(candidate.clone());
            }
        }
        return None;
    }

    if !(specifier.starts_with('.') || specifier.starts_with('/')) {
        return None;
    }
    let base = jsp::resolve(&from_dir, &[specifier]);
    if file_set.iter().any(|f| *f == base) {
        return Some(base);
    }
    for ext in RESOLVABLE_CODE_EXTS {
        let with_ext = format!("{base}{ext}");
        if file_set.iter().any(|f| *f == with_ext) {
            return Some(with_ext);
        }
    }
    for ext in RESOLVABLE_CODE_EXTS {
        let index_file = jsp::join(&[&base, &format!("index{ext}")]);
        if file_set.iter().any(|f| *f == index_file) {
            return Some(index_file);
        }
    }
    None
}

/// Build `(file, imports)` pairs in file order, deduplicated.
pub fn build_import_graph(files: &[String]) -> Vec<(String, Vec<String>)> {
    build_import_graph_reporting(files, &mut |_, _| {})
}

/// Build `(file, imports)` pairs, reporting unreadable files via `on_read_error`.
pub fn build_import_graph_reporting(
    files: &[String],
    on_read_error: &mut dyn FnMut(&str, &std::io::Error),
) -> Vec<(String, Vec<String>)> {
    build_import_graph_with_lines(files, on_read_error)
        .into_iter()
        .map(|(file, edges, _)| {
            let deps = edges.into_iter().map(|(d, _)| d).collect();
            (file, deps)
        })
        .collect()
}

/// Build `(file, Vec<(resolved_import, import_line)>, decoded_content)` for
/// cross-file analysis (`circular-module-import`, `missing-health-probe`, `importedBy`).
pub fn build_import_graph_with_lines(
    files: &[String],
    on_read_error: &mut dyn FnMut(&str, &std::io::Error),
) -> Vec<(String, Vec<(String, usize)>, String)> {
    let mut graph = Vec::new();
    for file in files {
        let bytes = match std::fs::read(file) {
            Ok(c) => c,
            Err(e) => {
                on_read_error(file, &e);
                continue;
            }
        };
        let content = crate::util::decode_utf8(&bytes);
        let mut imports: Vec<(String, usize)> = Vec::new();
        for imp in extract_imports(&content, file) {
            if let Some(resolved) = resolve_import(&imp.specifier, file, files) {
                if !imports.iter().any(|(r, _)| r == &resolved) {
                    imports.push((resolved, imp.line));
                }
            }
        }
        graph.push((file.clone(), imports, content));
    }
    graph
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_and_filters() {
        assert!(has_scannable_extension("src/server.ts"));
        assert!(has_scannable_extension("app/routes.py"));
        assert!(has_scannable_extension("migrations/001.sql"));
        assert!(has_scannable_extension("prisma/schema.prisma"));
        assert!(has_scannable_extension("openapi.yaml"));
        assert!(has_scannable_extension("Dockerfile"));
        assert!(has_scannable_extension(".env.example"));
        // Live .env and test files skipped on directory walk
        assert!(!has_scannable_extension(".env"));
        assert!(!has_scannable_extension(".env.local"));
        assert!(!has_scannable_extension("src/orders.test.ts"));
        assert!(!has_scannable_extension("tests/test_orders.py"));
        assert!(!has_scannable_extension("src/Button.tsx"));

        let entry = |ext: &str, engine: &str| ExtensionEntry {
            ext: ext.to_string(),
            engine: engine.to_string(),
        };
        let tsx = vec![entry(".tsx", "text")];
        assert!(has_scannable_extension_with("src/route.tsx", &tsx));
    }

    #[test]
    fn imports() {
        let root = if cfg!(windows) { "C:\\p" } else { "/p" };
        let a = jsp::join(&[root, "a.ts"]);
        let b_index = jsp::join(&[root, "b", "index.ts"]);
        let py_a = jsp::join(&[root, "py_a.py"]);
        let py_b = jsp::join(&[root, "py_b.py"]);
        let files = vec![a.clone(), b_index.clone(), py_a.clone(), py_b.clone()];
        assert_eq!(resolve_import("./a", &b_index, &files), None);
        assert_eq!(
            resolve_import("./b", &a, &files).as_deref(),
            Some(b_index.as_str())
        );
        assert_eq!(
            resolve_import(".py_b", &py_a, &files).as_deref(),
            Some(py_b.as_str())
        );
        assert_eq!(resolve_import("express", &a, &files), None);
    }
}
