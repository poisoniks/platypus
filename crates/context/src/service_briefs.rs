//! Persisted service/bounded-context briefs under `.platypus/services/<slug>.md`.

use crate::jsp;
use crate::target_slug::{legacy_slug_from_target, slug_from_target};
use crate::url;
use crate::util::{exists, js_trim, read_dir_names, safe_read};
use serde_json::{Map, Value};

pub const SERVICE_BRIEF_VERSION: u32 = 1;

pub fn get_service_brief_dir(project_root: &str) -> String {
    jsp::join(&[project_root, ".platypus", "services"])
}

fn normalize_route_target(route: &str) -> Option<String> {
    if !route.starts_with('/') || route.contains("..") {
        return None;
    }
    let cut = route.split(|c| c == '?' || c == '#').next().unwrap_or("");
    let mut collapsed = String::with_capacity(cut.len());
    let mut prev_slash = false;
    for c in cut.chars() {
        if c == '/' {
            if !prev_slash {
                collapsed.push('/');
            }
            prev_slash = true;
        } else {
            prev_slash = false;
            collapsed.push(c);
        }
    }
    let stripped = collapsed.strip_suffix('/').unwrap_or(&collapsed);
    let normalized = if stripped.is_empty() { "/" } else { stripped };
    Some(format!("route:{}", normalized))
}

/// Normalize a service brief target (file path, `route:/v1/orders`, or URL)
/// relative to `cwd` within `project_root`.
pub fn normalize_service_target(target: Option<&str>, project_root: &str, cwd: &str) -> Option<String> {
    let target = target?;
    let trimmed = js_trim(target);
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let mut u = url::parse(trimmed)?;
        u.hash.clear();
        u.search.clear();
        let s = u.to_string();
        let s = s.strip_suffix('/').unwrap_or(&s).to_string();
        return Some(if s.is_empty() { u.origin() } else { s });
    }
    if lower.starts_with("route:") {
        let idx = trimmed.find(':').unwrap();
        return normalize_route_target(js_trim(&trimmed[idx + 1..]));
    }
    if trimmed == "/" {
        return normalize_route_target(trimmed);
    }
    if trimmed.starts_with('/') {
        let absolute = jsp::resolve(project_root, &[trimmed]);
        let rel = jsp::relative(project_root, project_root, &absolute);
        let is_project_file = !rel.is_empty() && !rel.starts_with("..") && !jsp::is_absolute(&rel);
        if !is_project_file && !exists(&absolute) {
            return normalize_route_target(trimmed);
        }
    }
    let abs = if jsp::is_absolute(trimmed) { trimmed.to_string() } else { jsp::resolve(cwd, &[trimmed]) };
    let rel = jsp::relative(project_root, project_root, &abs);
    if rel.is_empty() || rel == "." || rel.starts_with("..") || jsp::is_absolute(&rel) {
        return None;
    }
    Some(jsp::to_posix(&rel))
}

pub fn service_brief_path_for_target(target: Option<&str>, project_root: &str, cwd: &str) -> Option<String> {
    let normalized = normalize_service_target(target, project_root, cwd)?;
    let slug_input = match normalized.strip_prefix("route:") {
        Some(rest) => format!("route{}", rest),
        None => normalized.clone(),
    };
    let slug = slug_from_target(Some(&slug_input), project_root)?;
    Some(jsp::join(&[&get_service_brief_dir(project_root), &format!("{}.md", slug)]))
}

fn legacy_service_brief_path_for_target(target: Option<&str>, project_root: &str) -> Option<String> {
    let normalized = normalize_service_target(target, project_root, project_root)?;
    let slug_input = match normalized.strip_prefix("route:") {
        Some(rest) => format!("route{}", rest),
        None => normalized.clone(),
    };
    let slug = legacy_slug_from_target(Some(&slug_input), project_root)?;
    Some(jsp::join(&[&get_service_brief_dir(project_root), &format!("{}.md", slug)]))
}

#[derive(Debug, Clone)]
pub struct ServiceBrief {
    pub path: Option<String>,
    pub text: String,
    pub body: String,
    pub meta: Map<String, Value>,
    pub slug: Option<String>,
    pub primary_target: Option<String>,
    pub related_targets: Vec<String>,
    pub targets: Vec<String>,
}

fn is_json_start(raw: &str) -> bool {
    raw.starts_with('[') || raw.starts_with('{') || raw.starts_with('"')
}

fn is_json_scalar(raw: &str) -> bool {
    if raw == "true" || raw == "false" || raw == "null" {
        return true;
    }
    let s = raw.strip_prefix('-').unwrap_or(raw);
    let mut parts = s.splitn(2, '.');
    let int = parts.next().unwrap_or("");
    if int.is_empty() || !int.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(f) => !f.is_empty() && f.chars().all(|c| c.is_ascii_digit()),
    }
}

pub fn split_frontmatter(text: &str) -> Option<(String, usize)> {
    let after_open = if let Some(r) = text.strip_prefix("---\r\n") {
        (r, 5)
    } else if let Some(r) = text.strip_prefix("---\n") {
        (r, 4)
    } else {
        return None;
    };
    let (rest, open_len) = after_open;
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' && rest[i + 1..].starts_with("---") {
            let inner_end = if i > 0 && bytes[i - 1] == b'\r' { i - 1 } else { i };
            let after = &rest[i + 4..];
            let tail_len = if after.starts_with("\r\n") {
                Some(2)
            } else if after.starts_with('\n') {
                Some(1)
            } else if after.is_empty() {
                Some(0)
            } else {
                None
            };
            if let Some(t) = tail_len {
                let inner = rest[..inner_end].to_string();
                return Some((inner, open_len + i + 4 + t));
            }
        }
        i += 1;
    }
    None
}

pub fn parse_service_brief(text: &str, file_path: Option<&str>) -> ServiceBrief {
    let mut meta = Map::new();
    let fm = split_frontmatter(text);
    if let Some((inner, _)) = &fm {
        for line in inner.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let Some(colon) = line.find(':') else { continue };
            let key = js_trim(&line[..colon]);
            let raw = js_trim(&line[colon + 1..]);
            if key.is_empty() {
                continue;
            }
            if is_json_start(raw) || is_json_scalar(raw) {
                if let Ok(v) = serde_json::from_str::<Value>(raw) {
                    meta.insert(key.to_string(), v);
                    continue;
                }
            }
            let mut v = raw;
            if v.starts_with('\'') || v.starts_with('"') {
                v = &v[1..];
            }
            if v.ends_with('\'') || v.ends_with('"') {
                v = &v[..v.len() - 1];
            }
            meta.insert(key.to_string(), Value::String(v.to_string()));
        }
    }
    let primary_target = meta.get("primary_target").and_then(|v| v.as_str()).map(|s| s.to_string());
    let related_targets: Vec<String> = meta
        .get("related_targets")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default();
    let body = match &fm {
        Some((_, len)) => js_trim(&text[*len..]).to_string(),
        None => js_trim(text).to_string(),
    };
    let slug = match meta.get("slug").and_then(|v| v.as_str()) {
        Some(s) => Some(s.to_string()),
        None => file_path.map(|p| jsp::basename_ext(p, ".md")),
    };
    let mut targets: Vec<String> = Vec::new();
    if let Some(p) = &primary_target {
        if !p.is_empty() {
            targets.push(p.clone());
        }
    }
    for r in &related_targets {
        if !r.is_empty() {
            targets.push(r.clone());
        }
    }
    ServiceBrief {
        path: file_path.map(|s| s.to_string()),
        text: text.to_string(),
        body,
        meta,
        slug,
        primary_target,
        related_targets,
        targets,
    }
}

pub fn list_service_briefs(project_root: &str) -> Vec<ServiceBrief> {
    let dir = get_service_brief_dir(project_root);
    let Some(names) = read_dir_names(&dir) else { return vec![] };
    let mut names: Vec<String> = names.into_iter().filter(|n| n.ends_with(".md")).collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|name| {
            let fp = jsp::join(&[&dir, &name]);
            safe_read(&fp).map(|t| parse_service_brief(&t, Some(&fp)))
        })
        .collect()
}

pub struct ServiceResolution {
    pub brief: Option<ServiceBrief>,
    pub candidates: Vec<ServiceBrief>,
    pub reason: &'static str,
}

pub fn resolve_service_brief(project_root: &str, target: Option<&str>) -> ServiceResolution {
    resolve_service_brief_from(project_root, project_root, target)
}

pub fn resolve_service_brief_from(project_root: &str, cwd: &str, target: Option<&str>) -> ServiceResolution {
    let briefs = list_service_briefs(project_root);
    let Some(target) = target.filter(|t| !t.is_empty()) else {
        let n = briefs.len();
        return ServiceResolution {
            brief: if n == 1 { Some(briefs[0].clone()) } else { None },
            reason: if n == 1 { "only-brief" } else if n > 1 { "ambiguous" } else { "none" },
            candidates: briefs,
        };
    };
    let Some(normalized) = normalize_service_target(Some(target), project_root, cwd) else {
        return ServiceResolution { brief: None, candidates: briefs, reason: "invalid-target" };
    };
    let exact_path = service_brief_path_for_target(Some(&normalized), project_root, project_root);
    let legacy_path = legacy_service_brief_path_for_target(Some(&normalized), project_root);
    let exact = briefs
        .iter()
        .find(|b| b.path == exact_path && (b.targets.is_empty() || b.targets.contains(&normalized)))
        .or_else(|| {
            briefs.iter().find(|b| b.path == legacy_path && b.targets.contains(&normalized))
        });
    if let Some(exact) = exact {
        return ServiceResolution { brief: Some(exact.clone()), candidates: briefs, reason: "slug" };
    }
    let mut mapped: Vec<ServiceBrief> = briefs.iter().filter(|b| b.targets.contains(&normalized)).cloned().collect();
    if mapped.is_empty() {
        let spellings = workspace_prefixed(&normalized, project_root);
        let legacy = |t: &String| spellings.contains(t) && !exists(&jsp::join(&[project_root, t]));
        mapped = briefs.iter().filter(|b| b.targets.iter().any(legacy)).cloned().collect();
    }
    let n = mapped.len();
    ServiceResolution {
        brief: if n == 1 { Some(mapped[0].clone()) } else { None },
        candidates: if n > 1 { mapped } else { briefs },
        reason: if n == 1 { "mapping" } else if n > 1 { "ambiguous-target" } else { "not-found" },
    }
}

fn workspace_prefixed(normalized: &str, project_root: &str) -> Vec<String> {
    let root = jsp::to_posix(project_root);
    let parts: Vec<&str> = root.split('/').filter(|p| !p.is_empty()).collect();
    (0..parts.len()).map(|i| format!("{}/{}", parts[i..].join("/"), normalized)).collect()
}

pub fn write_service_brief(
    project_root: &str,
    cwd: &str,
    primary_target: &str,
    related_targets: &[String],
    body: &str,
) -> Result<String, String> {
    let normalized_primary = normalize_service_target(Some(primary_target), project_root, cwd)
        .ok_or_else(|| "service brief requires a concrete project-relative primary target or URL".to_string())?;
    let mut related: Vec<String> = Vec::new();
    for t in related_targets {
        if let Some(n) = normalize_service_target(Some(t), project_root, cwd) {
            if n != normalized_primary && !related.contains(&n) {
                related.push(n);
            }
        }
    }
    let slug = slug_from_target(Some(&normalized_primary), project_root);
    let file_path = service_brief_path_for_target(Some(&normalized_primary), project_root, project_root)
        .ok_or_else(|| "service brief requires a concrete project-relative primary target or URL".to_string())?;
    let _ = std::fs::create_dir_all(jsp::dirname(&file_path));
    let frontmatter = [
        "---".to_string(),
        format!("version: {}", SERVICE_BRIEF_VERSION),
        format!("slug: {}", serde_json::to_string(&slug).unwrap()),
        format!("primary_target: {}", serde_json::to_string(&normalized_primary).unwrap()),
        format!("related_targets: {}", serde_json::to_string(&related).unwrap()),
        "---".to_string(),
    ]
    .join("\n");
    let content = format!("{}\n\n{}\n", frontmatter, js_trim(body));
    std::fs::write(&file_path, content).map_err(|e| e.to_string())?;
    Ok(file_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TMP_SEQ: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn reads_relative_file_targets_from_cwd() {
        let tmp = std::env::temp_dir().to_string_lossy().into_owned();
        let repo = jsp::join(&[tmp.as_str(), "platypus-svc-cwd-target-repo"]);
        let root = jsp::join(&[repo.as_str(), "services", "orders"]);
        let src = jsp::join(&[root.as_str(), "src"]);
        let normalize = |target: &str, cwd: &str| normalize_service_target(Some(target), &root, cwd);
        assert_eq!(normalize("services/orders/src/routes.ts", &repo).as_deref(), Some("src/routes.ts"));
        assert_eq!(normalize("handlers/create.ts", &src).as_deref(), Some("src/handlers/create.ts"));
        assert_eq!(normalize("services/orders", &repo), None);
        assert_eq!(normalize("/v1/orders", &repo).as_deref(), Some("route:/v1/orders"));
    }

    #[test]
    fn write_and_resolve_service_brief() {
        let root = std::env::temp_dir().join(format!(
            "platypus-service-brief-{}-{}",
            std::process::id(),
            TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let root_s = root.to_string_lossy().into_owned();
        let path = write_service_brief(
            &root_s,
            &root_s,
            "src/orders/router.ts",
            &["src/orders/service.ts".into()],
            "# Orders API\n\nMode: transact\n",
        )
        .unwrap();
        assert!(path.contains(".platypus") && path.contains("services"));
        let res = resolve_service_brief(&root_s, Some("src/orders/service.ts"));
        assert_eq!(res.reason, "mapping");
        assert_eq!(res.brief.unwrap().primary_target.as_deref(), Some("src/orders/router.ts"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
