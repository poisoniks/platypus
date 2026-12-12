//! `ARCHITECTURE.md` and `.platypus/architecture.json` discovery, parsing,
//! and caching for `platypus detect` and `crates/hook`.

use std::collections::HashMap;
use std::rc::Rc;

use platypus_context::architecture_parser::parse_architecture_md;
use platypus_context::context::{first_existing, ARCHITECTURE_NAMES, FALLBACK_DIRS};
use platypus_core::architecture::ArchitecturePolicy;
use serde_json::{Map, Value};

use crate::jsp;
use crate::util::{exists, read_json, read_text};

pub(crate) const PROJECT_ROOT_MARKERS: &[&str] = &[
    ".git",
    "package.json",
    "pyproject.toml",
    "Cargo.toml",
    "go.mod",
    ".platypus",
];

pub type ArchitectureCache = HashMap<String, Option<Rc<ArchitecturePolicy>>>;

#[derive(Debug, Clone, PartialEq)]
pub struct ArchitectureDocPath {
    pub path: String,
    pub context_dir: String,
}

/// Locate `ARCHITECTURE.md` under `dir` (or `.agents/context`, `docs`).
pub fn resolve_architecture_md_path(dir: &str) -> Option<ArchitectureDocPath> {
    if let Some(root) = first_existing(dir, &ARCHITECTURE_NAMES) {
        return Some(ArchitectureDocPath {
            path: root,
            context_dir: dir.to_string(),
        });
    }
    for rel in FALLBACK_DIRS {
        let sub = jsp::resolve(dir, &[rel]);
        if let Some(found) = first_existing(&sub, &ARCHITECTURE_NAMES) {
            return Some(ArchitectureDocPath {
                path: found,
                context_dir: sub,
            });
        }
    }
    None
}

/// Locate `.platypus/architecture.json` (or `ARCHITECTURE.json`).
pub fn resolve_architecture_sidecar_path(dir: &str, context_dir: &str) -> Option<String> {
    let candidates = [
        jsp::join(&[dir, ".platypus", "architecture.json"]),
        jsp::join(&[dir, "ARCHITECTURE.json"]),
        jsp::join(&[context_dir, "ARCHITECTURE.json"]),
    ];
    for c in candidates {
        if exists(&c) {
            return Some(c);
        }
    }
    None
}

fn str_at(map: &Map<String, Value>, path: &[&str]) -> Option<String> {
    let mut cur: Option<&Value> = None;
    for (idx, seg) in path.iter().enumerate() {
        cur = if idx == 0 {
            map.get(*seg)
        } else {
            cur.and_then(Value::as_object).and_then(|o| o.get(*seg))
        };
    }
    cur.and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn u64_at(map: &Map<String, Value>, path: &[&str]) -> Option<u64> {
    let mut cur: Option<&Value> = None;
    for (idx, seg) in path.iter().enumerate() {
        cur = if idx == 0 {
            map.get(*seg)
        } else {
            cur.and_then(Value::as_object).and_then(|o| o.get(*seg))
        };
    }
    cur.and_then(Value::as_u64).or_else(|| {
        cur.and_then(Value::as_f64)
            .filter(|f| f.is_finite() && *f >= 0.0)
            .map(|f| f as u64)
    })
}

fn string_array_at(map: &Map<String, Value>, path: &[&str]) -> Vec<String> {
    let mut cur: Option<&Value> = None;
    for (idx, seg) in path.iter().enumerate() {
        cur = if idx == 0 {
            map.get(*seg)
        } else {
            cur.and_then(Value::as_object).and_then(|o| o.get(*seg))
        };
    }
    cur.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn apply_map(policy: &mut ArchitecturePolicy, map: &Map<String, Value>, overwrite: bool) {
    let set_opt = |slot: &mut Option<String>, val: Option<String>| {
        if let Some(v) = val {
            if overwrite || slot.is_none() {
                *slot = Some(v);
            }
        }
    };
    set_opt(&mut policy.topology, str_at(map, &["topology"]));
    set_opt(&mut policy.api_style, str_at(map, &["api", "style"]));
    set_opt(&mut policy.api_versioning, str_at(map, &["api", "versioning"]));
    set_opt(&mut policy.api_pagination, str_at(map, &["api", "pagination"]));
    set_opt(
        &mut policy.api_error_envelope,
        str_at(map, &["api", "errorEnvelope"]),
    );
    set_opt(
        &mut policy.primary_store,
        str_at(map, &["data", "primaryStore"]),
    );
    set_opt(&mut policy.id_format, str_at(map, &["data", "idFormat"]));
    set_opt(&mut policy.migrations, str_at(map, &["data", "migrations"]));
    set_opt(&mut policy.logging, str_at(map, &["observability", "logging"]));
    set_opt(&mut policy.tracing, str_at(map, &["observability", "tracing"]));
    if let Some(ms) = u64_at(map, &["resilience", "defaultTimeoutMs"]) {
        if overwrite || policy.default_timeout_ms.is_none() {
            policy.default_timeout_ms = Some(ms);
        }
    }
    let layers = string_array_at(map, &["layers", "order"]);
    if !layers.is_empty() && (overwrite || policy.layers_order.is_empty()) {
        policy.layers_order = layers;
    }
}

fn mtime_nanos(path: &str) -> Option<u128> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_nanos())
}

/// Load `ArchitecturePolicy` rooted at `dir` if `ARCHITECTURE.md` or
/// `.platypus/architecture.json` exists there.
pub fn load_architecture_at(dir: &str) -> Option<ArchitecturePolicy> {
    let doc = resolve_architecture_md_path(dir);
    let ctx_dir = doc
        .as_ref()
        .map(|d| d.context_dir.as_str())
        .unwrap_or(dir);
    let sidecar = resolve_architecture_sidecar_path(dir, ctx_dir);
    if doc.is_none() && sidecar.is_none() {
        return None;
    }

    let mut policy = ArchitecturePolicy {
        present: true,
        source_path: doc.as_ref().map(|d| d.path.clone()),
        sidecar_path: sidecar.clone(),
        root_dir: Some(dir.to_string()),
        ..Default::default()
    };

    if let (Some(d), Some(s)) = (&doc, &sidecar) {
        if let (Some(md_t), Some(js_t)) = (mtime_nanos(&d.path), mtime_nanos(s)) {
            policy.md_newer_than_json = md_t > js_t;
        }
    }

    if let Some(sidecar_path) = &sidecar {
        if let Some(Value::Object(map)) = read_json(sidecar_path) {
            apply_map(&mut policy, &map, false);
        }
    }

    if let Some(d) = &doc {
        if let Some(md) = read_text(&d.path) {
            let parsed = parse_architecture_md(&md);
            if let Some(fm) = parsed.frontmatter {
                apply_map(&mut policy, &fm, true);
            }
        }
    }

    Some(policy)
}

fn is_project_boundary(dir: &str) -> bool {
    PROJECT_ROOT_MARKERS
        .iter()
        .any(|m| exists(&jsp::join(&[dir, m])))
}

/// Walk upward from `target_path` (stopping at project markers, `cwd`, or `home`)
/// to locate and cache the governing `ArchitecturePolicy`.
pub fn load_architecture_for_target(
    target_path: &str,
    mut cache: Option<&mut ArchitectureCache>,
    cwd: &str,
    home: &str,
) -> Option<Rc<ArchitecturePolicy>> {
    let abs = jsp::resolve(cwd, &[target_path]);
    let start_dir = if std::fs::metadata(&abs).map(|m| m.is_dir()).unwrap_or(false) {
        abs
    } else {
        jsp::dirname(&abs)
    };
    let home_norm = if home.is_empty() {
        String::new()
    } else {
        jsp::resolve(cwd, &[home])
    };

    let mut cur = start_dir;
    loop {
        if !home_norm.is_empty() && cur == home_norm {
            return None;
        }
        let cache_key = format!("root:{cur}");
        if let Some(c) = cache.as_deref() {
            if let Some(cached) = c.get(&cache_key) {
                if cached.is_some() {
                    return cached.clone();
                }
                // Cached None at this directory: continue walking up unless at project root.
                if is_project_boundary(&cur) {
                    return None;
                }
                let parent = jsp::dirname(&cur);
                if parent == cur {
                    return None;
                }
                cur = parent;
                continue;
            }
        }

        let loaded = load_architecture_at(&cur).map(Rc::new);
        if let Some(c) = cache.as_deref_mut() {
            c.insert(cache_key, loaded.clone());
        }
        if loaded.is_some() {
            return loaded;
        }
        if is_project_boundary(&cur) {
            return None;
        }
        let parent = jsp::dirname(&cur);
        if parent == cur {
            return None;
        }
        cur = parent;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_frontmatter_policy_for_nested_file() {
        let dir = std::env::temp_dir().join(format!("platypus-arch-load-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/domain")).unwrap();
        std::fs::write(
            dir.join("ARCHITECTURE.md"),
            "---\nname: Billing\ntopology: modular-monolith\napi:\n  pagination: cursor\n  errorEnvelope: rfc9457\ndata:\n  idFormat: uuidv7\nlayers:\n  order: [domain, application, infrastructure, transport]\nobservability:\n  logging: pino-json\nresilience:\n  defaultTimeoutMs: 5000\n---\n# Billing\n",
        )
        .unwrap();
        let file = dir.join("src/domain/order.ts");
        std::fs::write(&file, "export {};\n").unwrap();

        let mut cache = ArchitectureCache::new();
        let policy = load_architecture_for_target(
            file.to_str().unwrap(),
            Some(&mut cache),
            dir.to_str().unwrap(),
            "",
        )
        .expect("policy should load");
        assert!(policy.present);
        assert_eq!(policy.api_pagination.as_deref(), Some("cursor"));
        assert_eq!(policy.api_error_envelope.as_deref(), Some("rfc9457"));
        assert_eq!(policy.id_format.as_deref(), Some("uuidv7"));
        assert_eq!(policy.logging.as_deref(), Some("pino-json"));
        assert_eq!(policy.default_timeout_ms, Some(5000));
        assert_eq!(
            policy.layers_order,
            vec!["domain", "application", "infrastructure", "transport"]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
