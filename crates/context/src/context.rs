//! Context resolution (`resolve_context`, `load_context`), monorepo workspace
//! discovery, and v1 backend signal heuristics.

use crate::artifact_schema::VALID_TOPOLOGIES;
use crate::jsp;
use crate::service_briefs::resolve_service_brief;
use crate::target_args::{has_target_option, TargetOptions};
use crate::util::{
    exists, homedir, js_trim, read_dir_entries, read_json, safe_read, Env,
};
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::Value;
use std::collections::BTreeMap;

pub const SYSTEM_NAMES: [&str; 3] = ["SYSTEM.md", "System.md", "system.md"];
pub const ARCHITECTURE_NAMES: [&str; 3] = ["ARCHITECTURE.md", "Architecture.md", "architecture.md"];
pub const FALLBACK_DIRS: [&str; 2] = [".agents/context", "docs"];
pub const MONOREPO_MARKER_FILES: [&str; 4] = ["pnpm-workspace.yaml", "turbo.json", "nx.json", "lerna.json"];
pub const MONOREPO_FALLBACK_PROJECT_DIRS: [&str; 3] = ["apps", "packages", "services"];
pub const WORKSPACE_DISCOVERY_IGNORED_DIRS: [&str; 14] = [
    "node_modules", ".git", "dist", "build", ".next", ".nuxt", ".svelte-kit", ".turbo", ".cache", "coverage",
    "vendor", "vendors", "__pycache__", ".venv",
];
const BACKEND_SOURCE_DIRS: [&str; 10] = [
    "src", "app", "server", "api", "backend", "services", "lib", "db", "migrations", "prisma",
];
const BACKEND_EXTENSIONS: [&str; 5] = [".py", ".sql", ".prisma", ".graphql", ".gql"];
const BACKEND_JS_EXTENSIONS: [&str; 6] = [".ts", ".mts", ".cts", ".js", ".mjs", ".cjs"];
const BACKEND_SCAN_FILE_LIMIT: usize = 250;
const BACKEND_SCAN_DEPTH_LIMIT: usize = 4;

pub fn all_context_names() -> Vec<&'static str> {
    let mut v: Vec<&str> = SYSTEM_NAMES.to_vec();
    v.extend(ARCHITECTURE_NAMES.iter());
    v
}

pub fn first_existing(dir: &str, names: &[&str]) -> Option<String> {
    for n in names {
        let abs = jsp::join(&[dir, n]);
        if exists(&abs) {
            return Some(abs);
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct Project {
    pub target_dir: String,
    pub project_root: String,
    pub repo_root: String,
    pub is_monorepo: bool,
}

#[derive(Debug, Clone)]
pub struct Resolved {
    pub context_dir: String,
    pub system_path: Option<String>,
    pub architecture_path: Option<String>,
    pub project_root: String,
    pub repo_root: String,
    pub is_monorepo: bool,
    pub target_dir: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BriefSummary {
    pub slug: Option<String>,
    pub path: String,
    #[serde(rename = "primaryTarget")]
    pub primary_target: Option<String>,
    #[serde(rename = "relatedTargets")]
    pub related_targets: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Ctx {
    pub has_system: bool,
    pub system: Option<String>,
    pub system_path: Option<String>,
    pub has_architecture: bool,
    pub architecture: Option<String>,
    pub architecture_path: Option<String>,
    pub context_dir: String,
    pub system_context_dir: Option<String>,
    pub architecture_context_dir: Option<String>,
    pub has_service_brief: bool,
    pub service_brief: Option<String>,
    pub service_brief_path: Option<String>,
    pub service_brief_reason: &'static str,
    pub service_brief_candidates: Vec<BriefSummary>,
    pub has_backend_implementation: bool,
    pub topology: Option<String>,
    pub project_root: String,
    pub repo_root: String,
    pub is_monorepo: bool,
}

pub fn resolve_context_dir(cwd: &str, options: &TargetOptions, env: &Env) -> String {
    resolve_context(cwd, options, env).context_dir
}

/// Load full project context (`SYSTEM.md`, `ARCHITECTURE.md`, `.platypus/services/`).
pub fn load_context(cwd: &str, options: &TargetOptions, env: &Env) -> Ctx {
    let resolved = resolve_context(cwd, options, env);
    let abs_cwd = jsp::resolve(cwd, &[]);
    let system = resolved.system_path.as_deref().and_then(safe_read);
    let architecture = resolved.architecture_path.as_deref().and_then(safe_read);
    let topology = extract_topology(system.as_deref());
    let target = if has_target_option(options) { options.target_path.as_deref() } else { None };
    let sr = resolve_service_brief(&resolved.project_root, target);
    let brief = sr.brief.clone();
    Ctx {
        has_system: system.as_deref().map(|p| !p.is_empty()).unwrap_or(false),
        system_path: resolved.system_path.as_deref().map(|p| jsp::relative(&abs_cwd, &abs_cwd, p)),
        has_architecture: architecture.as_deref().map(|d| !d.is_empty()).unwrap_or(false),
        architecture_path: resolved.architecture_path.as_deref().map(|p| jsp::relative(&abs_cwd, &abs_cwd, p)),
        context_dir: resolved.context_dir.clone(),
        system_context_dir: resolved.system_path.as_deref().map(jsp::dirname),
        architecture_context_dir: resolved.architecture_path.as_deref().map(jsp::dirname),
        has_service_brief: brief.is_some(),
        service_brief: brief.as_ref().map(|b| b.text.clone()),
        service_brief_path: brief.as_ref().and_then(|b| b.path.as_deref()).map(|p| jsp::relative(&abs_cwd, &abs_cwd, p)),
        service_brief_reason: sr.reason,
        service_brief_candidates: sr
            .candidates
            .iter()
            .map(|b| BriefSummary {
                slug: b.slug.clone(),
                path: jsp::relative(&abs_cwd, &abs_cwd, b.path.as_deref().unwrap_or("")),
                primary_target: b.primary_target.clone(),
                related_targets: b.related_targets.clone(),
            })
            .collect(),
        has_backend_implementation: has_backend_implementation(&resolved.project_root),
        topology,
        project_root: resolved.project_root,
        repo_root: resolved.repo_root,
        is_monorepo: resolved.is_monorepo,
        system,
        architecture,
    }
}

pub fn resolve_context(cwd: &str, options: &TargetOptions, env: &Env) -> Resolved {
    let abs_cwd = jsp::resolve(cwd, &[]);
    let project = resolve_project(&abs_cwd, options, env);
    let project_context_dir = resolve_local_context_dir(&project.project_root);
    let root_context_dir = if project.repo_root != project.project_root {
        resolve_local_context_dir(&project.repo_root)
    } else {
        None
    };
    let mut system_path = project_context_dir
        .as_deref()
        .and_then(|d| first_existing(d, &SYSTEM_NAMES))
        .or_else(|| root_context_dir.as_deref().and_then(|d| first_existing(d, &SYSTEM_NAMES)));
    let mut architecture_path = project_context_dir
        .as_deref()
        .and_then(|d| first_existing(d, &ARCHITECTURE_NAMES))
        .or_else(|| root_context_dir.as_deref().and_then(|d| first_existing(d, &ARCHITECTURE_NAMES)));
    let mut env_context_dir: Option<String> = None;
    if system_path.is_none() && architecture_path.is_none() {
        env_context_dir = resolve_env_context_dir(&abs_cwd, env);
        if let Some(d) = &env_context_dir {
            system_path = first_existing(d, &SYSTEM_NAMES);
            architecture_path = first_existing(d, &ARCHITECTURE_NAMES);
        }
    }
    let context_dir = if let Some(p) = &system_path {
        jsp::dirname(p)
    } else if let Some(d) = &architecture_path {
        jsp::dirname(d)
    } else {
        env_context_dir.clone().unwrap_or_else(|| project.project_root.clone())
    };
    Resolved {
        context_dir,
        system_path,
        architecture_path,
        project_root: project.project_root,
        repo_root: project.repo_root,
        is_monorepo: project.is_monorepo,
        target_dir: project.target_dir,
    }
}

pub fn resolve_project_root(cwd: &str, options: &TargetOptions, env: &Env) -> String {
    resolve_project(cwd, options, env).project_root
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TargetCandidate {
    pub name: String,
    pub path: String,
    #[serde(rename = "targetExample")]
    pub target_example: String,
    #[serde(rename = "systemStatus")]
    pub system_status: &'static str,
    #[serde(rename = "systemPath")]
    pub system_path: Option<String>,
    #[serde(rename = "architectureStatus")]
    pub architecture_status: &'static str,
    #[serde(rename = "architecturePath")]
    pub architecture_path: Option<String>,
}

pub struct TargetSelection {
    pub project_root: String,
    pub repo_root: String,
    pub target_candidates: Vec<TargetCandidate>,
    pub skipped_non_backend: usize,
}

/// Offers only workspaces with a v1 backend signal (`has_backend_signal`),
/// unless none match, in which case all workspaces are returned.
pub fn resolve_target_selection(cwd: &str, options: &TargetOptions, env: &Env) -> Option<TargetSelection> {
    target_selection(cwd, options, env, true)
}

/// Every workspace unfiltered (`doctor` sweeps all of them).
pub fn resolve_workspace_selection(cwd: &str, options: &TargetOptions, env: &Env) -> Option<TargetSelection> {
    target_selection(cwd, options, env, false)
}

fn target_selection(cwd: &str, options: &TargetOptions, env: &Env, backend_only: bool) -> Option<TargetSelection> {
    if has_target_option(options) {
        return None;
    }
    let project = resolve_project(cwd, &TargetOptions::default(), env);
    if !project.is_monorepo || jsp::resolve(&project.project_root, &[]) != jsp::resolve(&project.repo_root, &[]) {
        return None;
    }
    let (cands, skipped_non_backend) = if backend_only {
        discover_backend_target_candidates(&project.repo_root, env)
    } else {
        (discover_target_candidates(&project.repo_root, env), 0)
    };
    if cands.is_empty() {
        return None;
    }
    Some(TargetSelection {
        project_root: project.project_root,
        repo_root: project.repo_root,
        target_candidates: cands,
        skipped_non_backend,
    })
}

pub fn resolve_project(cwd: &str, options: &TargetOptions, env: &Env) -> Project {
    let abs_cwd = jsp::resolve(cwd, &[]);
    let target_dir = resolve_target_dir(&abs_cwd, options);
    let has_explicit_target = has_target_option(options) && target_dir != abs_cwd;
    let target_git_root = if has_explicit_target {
        find_git_boundary_root(&target_dir, env)
    } else {
        None
    };
    let mut repo_root = find_monorepo_root(&target_dir, env);
    if repo_root.is_none() {
        if let Some(tgr) = target_git_root.as_deref() {
            let cwd_git_root = find_git_boundary_root(&abs_cwd, env);
            if Some(tgr) != cwd_git_root.as_deref() {
                return Project {
                    project_root: nearest_target_context_root(tgr, &target_dir)
                        .unwrap_or_else(|| tgr.to_string()),
                    repo_root: tgr.to_string(),
                    is_monorepo: false,
                    target_dir,
                };
            }
        }
    }
    if repo_root.is_none() && target_dir != abs_cwd {
        if let Some(cwd_root) = find_monorepo_root(&abs_cwd, env) {
            if is_path_inside(&target_dir, &cwd_root) {
                repo_root = Some(cwd_root);
            }
        }
    }
    if repo_root.is_none() {
        let target_is_external = has_target_option(options)
            && target_dir != abs_cwd
            && !is_path_inside(&target_dir, &abs_cwd);
        if target_is_external {
            let target_repo_root = target_git_root.unwrap_or_else(|| target_dir.clone());
            return Project {
                project_root: nearest_target_context_root(&target_repo_root, &target_dir)
                    .unwrap_or_else(|| target_repo_root.clone()),
                repo_root: target_repo_root,
                is_monorepo: false,
                target_dir,
            };
        }
    }
    match repo_root {
        None => Project {
            project_root: nearest_target_context_root(&abs_cwd, &target_dir).unwrap_or_else(|| abs_cwd.clone()),
            repo_root: abs_cwd,
            is_monorepo: false,
            target_dir,
        },
        Some(root) => Project {
            project_root: resolve_workspace_project_root(&root, &target_dir).unwrap_or_else(|| root.clone()),
            repo_root: root,
            is_monorepo: true,
            target_dir,
        },
    }
}

pub fn find_git_boundary_root(start_dir: &str, env: &Env) -> Option<String> {
    let mut dir = jsp::resolve(start_dir, &[]);
    let home = jsp::resolve(&homedir(env), &[]);
    loop {
        if dir == home {
            return None;
        }
        if has_git_boundary(&dir) {
            return Some(dir);
        }
        let parent = jsp::dirname(&dir);
        if parent == dir {
            return None;
        }
        dir = parent;
    }
}

pub fn has_git_boundary(dir: &str) -> bool {
    exists(&jsp::join(&[dir, ".git"]))
}

pub fn is_path_inside(candidate: &str, root: &str) -> bool {
    let rel = jsp::relative("/", root, candidate);
    !rel.is_empty() && !rel.starts_with("..") && !jsp::is_absolute(&rel)
}

pub fn is_path_inside_or_equal(candidate: &str, root: &str) -> bool {
    jsp::resolve(candidate, &[]) == jsp::resolve(root, &[]) || is_path_inside(candidate, root)
}

fn resolve_local_context_dir(root: &str) -> Option<String> {
    let names = all_context_names();
    if first_existing(root, &names).is_some() {
        return Some(root.to_string());
    }
    for rel in FALLBACK_DIRS {
        let c = jsp::resolve(root, &[rel]);
        if first_existing(&c, &names).is_some() {
            return Some(c);
        }
    }
    None
}

fn resolve_env_context_dir(cwd: &str, env: &Env) -> Option<String> {
    let v = env.get("PLATYPUS_CONTEXT_DIR")?;
    let t = js_trim(v);
    if t.is_empty() {
        return None;
    }
    Some(if jsp::is_absolute(t) { t.to_string() } else { jsp::resolve(cwd, &[t]) })
}

pub fn resolve_target_path(cwd: &str, target_path: &str, env: &Env) -> String {
    let abs = if jsp::is_absolute(target_path) {
        target_path.to_string()
    } else {
        jsp::resolve(cwd, &[target_path])
    };
    if exists(&abs) {
        return abs;
    }
    find_unique_bare_target(cwd, target_path, env).unwrap_or(abs)
}

fn find_unique_bare_target(cwd: &str, target_path: &str, env: &Env) -> Option<String> {
    let abs_cwd = jsp::resolve(cwd, &[]);
    let abs = if jsp::is_absolute(target_path) {
        target_path.to_string()
    } else {
        jsp::resolve(&abs_cwd, &[target_path])
    };
    let rel = jsp::relative(&abs_cwd, &abs_cwd, &abs);
    if rel.is_empty() || rel.starts_with("..") || jsp::is_absolute(&rel) {
        return None;
    }
    let segments: Vec<&str> = rel.split(jsp::SEP).filter(|s| !s.is_empty()).collect();
    if segments.len() != 1 {
        return None;
    }
    let name = segments[0];
    let repo_root = find_monorepo_root(&abs_cwd, env)?;
    let matches: Vec<TargetCandidate> = discover_target_candidates(&repo_root, env)
        .into_iter()
        .filter(|c| c.name == name)
        .collect();
    if matches.len() != 1 {
        return None;
    }
    Some(jsp::resolve(&repo_root, &[&matches[0].path]))
}

fn resolve_target_dir(cwd: &str, options: &TargetOptions) -> String {
    let Some(tp) = options.target_path.as_deref() else { return cwd.to_string() };
    if js_trim(tp).is_empty() {
        return cwd.to_string();
    }
    let abs = if jsp::is_absolute(tp) { tp.to_string() } else { jsp::resolve(cwd, &[tp]) };
    match std::fs::metadata(&abs) {
        Ok(md) => {
            if md.is_dir() {
                abs
            } else {
                jsp::dirname(&abs)
            }
        }
        Err(_) => {
            if !jsp::extname(&abs).is_empty() {
                jsp::dirname(&abs)
            } else {
                abs
            }
        }
    }
}

fn find_monorepo_root(start: &str, env: &Env) -> Option<String> {
    let mut dir = jsp::resolve(start, &[]);
    let home = jsp::resolve(&homedir(env), &[]);
    loop {
        if dir == home {
            return None;
        }
        if is_monorepo_root(&dir) {
            return Some(dir);
        }
        if has_git_boundary(&dir) {
            return None;
        }
        let parent = jsp::dirname(&dir);
        if parent == dir {
            return None;
        }
        dir = parent;
    }
}

fn is_monorepo_root(dir: &str) -> bool {
    if read_project_patterns(dir).iter().any(|p| !normalize_workspace_pattern(p).starts_with('!')) {
        return true;
    }
    if !MONOREPO_MARKER_FILES.iter().any(|f| exists(&jsp::join(&[dir, f]))) {
        return false;
    }
    has_fallback_workspace_children(dir)
}

fn has_fallback_workspace_children(dir: &str) -> bool {
    for name in MONOREPO_FALLBACK_PROJECT_DIRS {
        let base = jsp::join(&[dir, name]);
        let Some(entries) = read_dir_entries(&base) else { continue };
        if entries.iter().any(|e| e.is_dir && !is_ignored_workspace_discovery_dir(&e.name)) {
            return true;
        }
    }
    false
}

pub fn is_ignored_workspace_discovery_dir(name: &str) -> bool {
    name.starts_with('.') || WORKSPACE_DISCOVERY_IGNORED_DIRS.contains(&name)
}

pub fn discover_target_candidates(repo_root: &str, env: &Env) -> Vec<TargetCandidate> {
    discover_candidate_roots(repo_root)
        .into_iter()
        .map(|c| build_target_candidate(repo_root, c.rel, c.root, env))
        .collect()
}

/// Filter workspace candidates to those showing a v1 backend signal (plus any
/// named explicitly in `.platypus/config.json` `projectRoots`). Falls back to
/// all candidates if none match.
pub fn discover_backend_target_candidates(repo_root: &str, env: &Env) -> (Vec<TargetCandidate>, usize) {
    let all = discover_candidate_roots(repo_root);
    let kept: Vec<CandidateRoot> = all.iter().filter(|c| c.explicit || has_backend_signal(&c.root)).cloned().collect();
    let (kept, skipped) = if kept.is_empty() {
        (all, 0)
    } else {
        let skipped = all.len() - kept.len();
        (kept, skipped)
    };
    let cands = kept.into_iter().map(|c| build_target_candidate(repo_root, c.rel, c.root, env)).collect();
    (cands, skipped)
}

#[derive(Debug, Clone)]
struct CandidateRoot {
    rel: String,
    root: String,
    explicit: bool,
}

fn discover_candidate_roots(repo_root: &str) -> Vec<CandidateRoot> {
    let mut order: Vec<String> = Vec::new();
    let mut roots: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let mut set = |rel: String, root: String, explicit: bool| {
        let was_explicit = match roots.get(&rel) {
            Some((_, e)) => *e,
            None => {
                order.push(rel.clone());
                false
            }
        };
        roots.insert(rel, (root, explicit || was_explicit));
    };
    let groups = read_project_pattern_groups(repo_root);
    for (gi, patterns) in groups.iter().enumerate() {
        for pattern in patterns {
            for root in discover_roots_for_pattern(repo_root, pattern) {
                let rel = jsp::to_posix(&jsp::relative("/", repo_root, &root));
                set(rel, root, gi == 0);
            }
        }
    }
    if MONOREPO_MARKER_FILES.iter().any(|f| exists(&jsp::join(&[repo_root, f]))) {
        for name in MONOREPO_FALLBACK_PROJECT_DIRS {
            let base = jsp::join(&[repo_root, name]);
            let Some(entries) = read_dir_entries(&base) else { continue };
            for e in entries {
                if !e.is_dir || is_ignored_workspace_discovery_dir(&e.name) {
                    continue;
                }
                let root = jsp::join(&[&base, &e.name]);
                let rel = jsp::to_posix(&jsp::relative("/", repo_root, &root));
                set(rel, root, false);
            }
        }
    }
    let mut entries: Vec<CandidateRoot> = order
        .into_iter()
        .filter(|rel| !rel.is_empty() && !rel.starts_with(".."))
        .filter(|rel| is_selectable_candidate(repo_root, rel, &groups))
        .map(|rel| {
            let (root, explicit) = roots.get(&rel).cloned().unwrap();
            CandidateRoot { rel, root, explicit }
        })
        .collect();
    entries.sort_by(|a, b| locale_compare(&a.rel, &b.rel));
    entries
}

fn build_target_candidate(repo_root: &str, rel: String, root: String, env: &Env) -> TargetCandidate {
    let target_example = find_target_example(repo_root, &root);
    let ctx = resolve_context(repo_root, &TargetOptions { target_path: Some(target_example.clone()) }, env);
    TargetCandidate {
        name: jsp::basename(&root),
        path: rel,
        target_example,
        system_status: context_source_status(ctx.system_path.as_deref(), repo_root, &root),
        system_path: context_source_path(ctx.system_path.as_deref(), repo_root),
        architecture_status: context_source_status(ctx.architecture_path.as_deref(), repo_root, &root),
        architecture_path: context_source_path(ctx.architecture_path.as_deref(), repo_root),
    }
}

/// Strict v1 JS/TS backend dependencies matched against `dependencies`,
/// `devDependencies`, and `peerDependencies`.
const BACKEND_JS_DEPENDENCIES: [&str; 31] = [
    "express", "fastify", "hono", "koa", "@nestjs/core", "@nestjs/common", "@hapi/hapi", "elysia",
    "@trpc/server", "apollo-server", "@apollo/server", "graphql-yoga", "prisma", "@prisma/client",
    "drizzle-orm", "typeorm", "knex", "sequelize", "mongoose", "pg", "mysql2", "ioredis", "bullmq",
    "amqplib", "kafkajs", "@temporalio/worker", "@temporalio/client", "socket.io", "ws", "pino",
    "winston",
];
const BACKEND_JS_DEPENDENCY_PREFIXES: [&str; 3] = ["@nestjs/", "@fastify/", "@trpc/"];

/// Fixed v1-ecosystem backend entry paths (JS/TS backend, Python, SQL/Prisma,
/// OpenAPI/Swagger, Docker). Excludes Go/Rust/Java/Ruby until v2.
const BACKEND_ENTRY_PATHS: [&str; 17] = [
    "pyproject.toml",
    "requirements.txt",
    "Pipfile",
    "prisma/schema.prisma",
    "schema.prisma",
    "Dockerfile",
    "Containerfile",
    "openapi.yaml",
    "openapi.yml",
    "openapi.json",
    "swagger.yaml",
    "swagger.yml",
    "swagger.json",
    "app/api",
    "src/app/api",
    "pages/api",
    "src/pages/api",
];

/// Directories listed one level deep (never recursed) for v1 backend artifacts.
const BACKEND_SHALLOW_DIRS: [&str; 12] = [
    "", "src", "app", "server", "api", "backend", "services", "db", "migrations", "prisma", "graphql", "schema",
];

fn has_backend_js_dependency(pkg: &Value) -> bool {
    ["dependencies", "devDependencies", "peerDependencies"]
        .iter()
        .filter_map(|f| pkg.get(*f).and_then(|v| v.as_object()))
        .flat_map(|deps| deps.keys())
        .any(|k| {
            BACKEND_JS_DEPENDENCIES.contains(&k.as_str())
                || BACKEND_JS_DEPENDENCY_PREFIXES.iter().any(|p| k.starts_with(p))
        })
}

fn is_v1_backend_artifact_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower == "dockerfile" || lower.starts_with("dockerfile.") || lower == "containerfile" || lower.starts_with("containerfile.") {
        return true;
    }
    if matches!(
        lower.as_str(),
        "openapi.yaml" | "openapi.yml" | "openapi.json" | "swagger.yaml" | "swagger.yml" | "swagger.json"
    ) {
        return true;
    }
    let ext = jsp::extname(&lower);
    BACKEND_EXTENSIONS.contains(&ext.as_str())
}

/// Whether `root` shows a strict v1-ecosystem backend signal: JS/TS backend
/// dependency in `package.json`, own `SYSTEM.md` or `ARCHITECTURE.md`, v1
/// backend entry path (Python manifest, Prisma, OpenAPI, Dockerfile, Next/Remix
/// API routes), or a one-level listing holding `.py`/`.sql`/`.prisma`/`.graphql`
/// or `Dockerfile*`.
pub fn has_backend_signal(root: &str) -> bool {
    if read_json(&jsp::join(&[root, "package.json"])).is_some_and(|pkg| has_backend_js_dependency(&pkg)) {
        return true;
    }
    if first_existing(root, &all_context_names()).is_some() {
        return true;
    }
    if BACKEND_ENTRY_PATHS.iter().any(|rel| exists(&jsp::join(&[root, rel]))) {
        return true;
    }
    BACKEND_SHALLOW_DIRS.iter().any(|rel| {
        let dir = if rel.is_empty() { root.to_string() } else { jsp::join(&[root, rel]) };
        let Some(entries) = read_dir_entries(&dir) else { return false };
        entries.iter().any(|e| e.is_file && is_v1_backend_artifact_name(&e.name))
    })
}

pub fn locale_compare(a: &str, b: &str) -> std::cmp::Ordering {
    fn key(c: char) -> (u8, u32) {
        if c.is_ascii_alphanumeric() {
            (2, c.to_ascii_lowercase() as u32)
        } else if c.is_ascii_digit() {
            (2, c as u32)
        } else {
            (1, c as u32)
        }
    }
    let ka: Vec<(u8, u32)> = a.chars().map(key).collect();
    let kb: Vec<(u8, u32)> = b.chars().map(key).collect();
    ka.cmp(&kb).then_with(|| {
        let la: Vec<u8> = a.chars().map(|c| if c.is_ascii_uppercase() { 1 } else { 0 }).collect();
        let lb: Vec<u8> = b.chars().map(|c| if c.is_ascii_uppercase() { 1 } else { 0 }).collect();
        la.cmp(&lb)
    })
}

fn context_source_status(file_path: Option<&str>, repo_root: &str, project_root: &str) -> &'static str {
    let Some(fp) = file_path else { return "missing" };
    let abs = jsp::resolve(fp, &[]);
    let abs_project = jsp::resolve(project_root, &[]);
    let abs_repo = jsp::resolve(repo_root, &[]);
    if is_path_inside_or_equal(&abs, &abs_project) {
        return if jsp::dirname(&abs) == abs_project { "child" } else { "fallback" };
    }
    if abs_project != abs_repo && is_path_inside_or_equal(&abs, &abs_repo) {
        return "inherited";
    }
    "fallback"
}

fn context_source_path(file_path: Option<&str>, repo_root: &str) -> Option<String> {
    let fp = file_path?;
    let rel = jsp::relative("/", repo_root, fp);
    if !rel.is_empty() && !rel.starts_with("..") && !jsp::is_absolute(&rel) {
        Some(jsp::to_posix(&rel))
    } else {
        Some(fp.to_string())
    }
}

fn discover_roots_for_pattern(repo_root: &str, raw: &str) -> Vec<String> {
    let pattern = normalize_workspace_pattern(raw);
    if pattern.is_empty() || pattern.starts_with('!') {
        return vec![];
    }
    let segments: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    if segments.is_empty() {
        return vec![];
    }
    let first_glob = segments.iter().position(|s| s.contains('*'));
    let literal_prefix: Vec<&str> = match first_glob {
        None => segments.clone(),
        Some(i) => segments[..i].to_vec(),
    };
    let mut parts: Vec<&str> = vec![repo_root];
    parts.extend(literal_prefix.iter());
    let base = jsp::join(&parts);
    if !exists(&base) {
        return vec![];
    }
    if segments.contains(&"**") {
        let mut package_roots: Vec<String> = Vec::new();
        walk_dirs(&base, &mut |dir| {
            if dir != base && is_candidate_project_root(dir) {
                package_roots.push(dir.to_string());
            }
        });
        if !package_roots.is_empty() {
            return package_roots;
        }
        return direct_child_dirs(&base);
    }
    expand_simple_pattern(repo_root, &segments, 0, repo_root)
}

fn expand_simple_pattern(repo_root: &str, segs: &[&str], index: usize, current: &str) -> Vec<String> {
    if index >= segs.len() {
        return if exists(current) { vec![current.to_string()] } else { vec![] };
    }
    let seg = segs[index];
    if !seg.contains('*') {
        return expand_simple_pattern(repo_root, segs, index + 1, &jsp::join(&[current, seg]));
    }
    let Some(entries) = read_dir_entries(current) else { return vec![] };
    let mut roots = Vec::new();
    for e in entries {
        if !e.is_dir || is_ignored_workspace_discovery_dir(&e.name) {
            continue;
        }
        if !segment_matches(seg, &e.name) {
            continue;
        }
        roots.extend(expand_simple_pattern(repo_root, segs, index + 1, &jsp::join(&[current, &e.name])));
    }
    roots
}

fn direct_child_dirs(dir: &str) -> Vec<String> {
    match read_dir_entries(dir) {
        Some(entries) => entries
            .into_iter()
            .filter(|e| e.is_dir && !is_ignored_workspace_discovery_dir(&e.name))
            .map(|e| jsp::join(&[dir, &e.name]))
            .collect(),
        None => vec![],
    }
}

fn walk_dirs(root: &str, visit: &mut dyn FnMut(&str)) {
    let Some(entries) = read_dir_entries(root) else { return };
    for e in entries {
        if !e.is_dir || is_ignored_workspace_discovery_dir(&e.name) {
            continue;
        }
        let dir = jsp::join(&[root, &e.name]);
        visit(&dir);
        walk_dirs(&dir, visit);
    }
}

fn is_candidate_project_root(dir: &str) -> bool {
    exists(&jsp::join(&[dir, "package.json"]))
        || exists(&jsp::join(&[dir, "pyproject.toml"]))
        || exists(&jsp::join(&[dir, "requirements.txt"]))
        || first_existing(dir, &all_context_names()).is_some()
        || exists(&jsp::join(&[dir, "src"]))
        || exists(&jsp::join(&[dir, "app"]))
        || exists(&jsp::join(&[dir, "server"]))
        || exists(&jsp::join(&[dir, "api"]))
}

fn find_target_example(repo_root: &str, project_root: &str) -> String {
    const EXAMPLES: [&str; 10] = [
        "src/index.ts",
        "src/server.ts",
        "src/app.ts",
        "src/main.ts",
        "src/main.py",
        "app/main.py",
        "main.py",
        "prisma/schema.prisma",
        "openapi.yaml",
        "src/index.js",
    ];
    for rel in EXAMPLES {
        let abs = jsp::join(&[project_root, rel]);
        if exists(&abs) {
            return jsp::to_posix(&jsp::relative("/", repo_root, &abs));
        }
    }
    jsp::to_posix(&jsp::relative("/", repo_root, project_root))
}

fn resolve_workspace_project_root(repo_root: &str, target_dir: &str) -> Option<String> {
    let rel = jsp::relative("/", repo_root, target_dir);
    if rel.is_empty() || rel.starts_with("..") || jsp::is_absolute(&rel) {
        return Some(repo_root.to_string());
    }
    let rel_segments: Vec<&str> = rel.split(jsp::SEP_CHAR).filter(|s| !s.is_empty()).collect();
    for patterns in read_project_pattern_groups(repo_root) {
        if is_excluded_by_workspace_pattern(&rel_segments, &patterns) {
            return Some(repo_root.to_string());
        }
        for pattern in &patterns {
            if let Some(pr) = project_root_from_workspace_pattern(repo_root, &rel_segments, pattern) {
                return Some(pr);
            }
        }
    }
    if rel_segments.len() >= 2 && MONOREPO_FALLBACK_PROJECT_DIRS.contains(&rel_segments[0]) {
        return Some(jsp::join(&[repo_root, rel_segments[0], rel_segments[1]]));
    }
    if let Some(n) = nearest_project_like_root(repo_root, target_dir) {
        return Some(n);
    }
    Some(repo_root.to_string())
}

fn is_selectable_candidate(repo_root: &str, rel: &str, groups: &[Vec<String>]) -> bool {
    let rel_segments: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    let platypus = &groups[0];
    let package = &groups[1];
    if is_excluded_by_workspace_pattern(&rel_segments, platypus) {
        return false;
    }
    for pattern in platypus {
        if let Some(boundary) = project_root_from_workspace_pattern(repo_root, &rel_segments, pattern) {
            let mut parts = vec![repo_root];
            parts.extend(rel_segments.iter());
            return jsp::resolve(&boundary, &[]) == jsp::resolve(&jsp::join(&parts), &[]);
        }
    }
    !is_excluded_by_workspace_pattern(&rel_segments, package)
}

fn is_excluded_by_workspace_pattern(rel_segments: &[&str], patterns: &[String]) -> bool {
    patterns.iter().any(|raw| {
        let p = normalize_workspace_pattern(raw);
        if !p.starts_with('!') {
            return false;
        }
        workspace_pattern_matches_rel(&p[1..], rel_segments)
    })
}

fn nearest_target_context_root(abs_cwd: &str, target_dir: &str) -> Option<String> {
    if !is_path_inside(target_dir, abs_cwd) {
        return None;
    }
    let root_fallbacks: Vec<String> = FALLBACK_DIRS.iter().map(|r| jsp::resolve(abs_cwd, &[r])).collect();
    let mut dir = jsp::resolve(target_dir, &[]);
    while !dir.is_empty() && dir != abs_cwd {
        if !root_fallbacks.contains(&dir) && resolve_local_context_dir(&dir).is_some() {
            return Some(dir);
        }
        let parent = jsp::dirname(&dir);
        if parent == dir {
            break;
        }
        dir = parent;
    }
    None
}

fn nearest_project_like_root(repo_root: &str, target_dir: &str) -> Option<String> {
    let mut dir = jsp::resolve(target_dir, &[]);
    let stop = jsp::resolve(repo_root, &[]);
    while !dir.is_empty() && dir != stop {
        if first_existing(&dir, &all_context_names()).is_some()
            || exists(&jsp::join(&[&dir, "package.json"]))
            || exists(&jsp::join(&[&dir, "pyproject.toml"]))
        {
            return Some(dir);
        }
        let parent = jsp::dirname(&dir);
        if parent == dir {
            break;
        }
        dir = parent;
    }
    None
}

fn nearest_package_root_between(repo_root: &str, target_dir: &str, stop_dir: &str) -> Option<String> {
    let mut dir = jsp::resolve(target_dir, &[]);
    let stop = jsp::resolve(stop_dir, &[]);
    let root = jsp::resolve(repo_root, &[]);
    while !dir.is_empty() && dir != stop && is_path_inside_or_equal(&dir, &root) {
        if exists(&jsp::join(&[&dir, "package.json"])) || exists(&jsp::join(&[&dir, "pyproject.toml"])) {
            return Some(dir);
        }
        let parent = jsp::dirname(&dir);
        if parent == dir {
            break;
        }
        dir = parent;
    }
    None
}

fn workspace_pattern_matches_rel(pattern: &str, rel_segments: &[&str]) -> bool {
    let norm = normalize_workspace_pattern(pattern);
    let segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        return false;
    }
    if segs.contains(&"**") {
        let first_glob = segs.iter().position(|s| s.contains('*'));
        let prefix: Vec<&str> = match first_glob {
            None => segs.clone(),
            Some(i) => segs[..i].to_vec(),
        };
        if rel_segments.len() < prefix.len() + 1 {
            return false;
        }
        for (i, p) in prefix.iter().enumerate() {
            if !segment_matches(p, rel_segments[i]) {
                return false;
            }
        }
        return true;
    }
    if rel_segments.len() < segs.len() {
        return false;
    }
    for (i, p) in segs.iter().enumerate() {
        if !segment_matches(p, rel_segments[i]) {
            return false;
        }
    }
    true
}

pub fn read_project_pattern_groups(repo_root: &str) -> Vec<Vec<String>> {
    let mut package: Vec<String> = Vec::new();
    package.extend(read_package_workspaces(repo_root));
    package.extend(read_pnpm_workspaces(repo_root));
    package.extend(read_lerna_workspaces(repo_root));
    let package: Vec<String> = package.into_iter().filter(|p| !p.is_empty()).collect();
    vec![read_platypus_project_roots(repo_root), package]
}

fn read_project_patterns(repo_root: &str) -> Vec<String> {
    read_project_pattern_groups(repo_root).into_iter().flatten().collect()
}

pub fn read_platypus_project_roots(repo_root: &str) -> Vec<String> {
    let mut patterns = Vec::new();
    for name in ["config.json", "config.local.json"] {
        let Some(cfg) = read_json(&jsp::join(&[repo_root, ".platypus", name])) else { continue };
        let Some(arr) = cfg.get("projectRoots").and_then(|v| v.as_array()) else { continue };
        for entry in arr {
            if let Some(s) = entry.as_str() {
                let t = js_trim(s);
                if !t.is_empty() {
                    patterns.push(t.to_string());
                }
            }
        }
    }
    patterns
}

fn value_strings(v: &Value) -> Vec<String> {
    match v.as_array() {
        Some(a) => a
            .iter()
            .map(|e| match e {
                Value::String(s) => s.clone(),
                Value::Null => "null".to_string(),
                other => other.to_string(),
            })
            .collect(),
        None => vec![],
    }
}

fn read_package_workspaces(repo_root: &str) -> Vec<String> {
    let Some(pkg) = read_json(&jsp::join(&[repo_root, "package.json"])) else { return vec![] };
    let Some(ws) = pkg.get("workspaces") else { return vec![] };
    if ws.is_array() {
        return value_strings(ws);
    }
    if let Some(p) = ws.get("packages") {
        if p.is_array() {
            return value_strings(p);
        }
    }
    vec![]
}

fn read_lerna_workspaces(repo_root: &str) -> Vec<String> {
    let Some(lerna) = read_json(&jsp::join(&[repo_root, "lerna.json"])) else { return vec![] };
    match lerna.get("packages") {
        Some(p) if p.is_array() => value_strings(p),
        _ => vec![],
    }
}

static PACKAGES_FLOW_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^packages:\s*\[(.*)\]\s*$").unwrap());
static PACKAGES_BLOCK_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^packages:\s*$").unwrap());
static YAML_KEY_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[A-Za-z0-9_-]+:\s*").unwrap());
static YAML_ITEM_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^-\s*(.+)$").unwrap());

fn read_pnpm_workspaces(repo_root: &str) -> Vec<String> {
    let Some(body) = safe_read(&jsp::join(&[repo_root, "pnpm-workspace.yaml"])) else { return vec![] };
    let mut patterns = Vec::new();
    let mut in_packages = false;
    for line in body.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let stripped = strip_yaml_inline_comment(line);
        let trimmed = js_trim(&stripped);
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(m) = PACKAGES_FLOW_RE.captures(trimmed) {
            patterns.extend(parse_yaml_flow_list(&m[1]));
            in_packages = false;
            continue;
        }
        if PACKAGES_BLOCK_RE.is_match(trimmed) {
            in_packages = true;
            continue;
        }
        if in_packages && YAML_KEY_RE.is_match(trimmed) {
            break;
        }
        if in_packages {
            if let Some(m) = YAML_ITEM_RE.captures(trimmed) {
                patterns.push(unquote_yaml_value(&m[1]));
            }
        }
    }
    patterns
}

fn strip_yaml_inline_comment(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut quote: Option<char> = None;
    for i in 0..chars.len() {
        let ch = chars[i];
        if (ch == '"' || ch == '\'') && (i == 0 || chars[i - 1] != '\\') {
            quote = if quote == Some(ch) { None } else { quote.or(Some(ch)) };
            continue;
        }
        if ch == '#' && quote.is_none() {
            return chars[..i].iter().collect();
        }
    }
    line.to_string()
}

fn parse_yaml_flow_list(body: &str) -> Vec<String> {
    let chars: Vec<char> = body.chars().collect();
    let mut items = Vec::new();
    let mut quote: Option<char> = None;
    let mut current = String::new();
    for i in 0..chars.len() {
        let ch = chars[i];
        if (ch == '"' || ch == '\'') && (i == 0 || chars[i - 1] != '\\') {
            quote = if quote == Some(ch) { None } else { quote.or(Some(ch)) };
            current.push(ch);
            continue;
        }
        if ch == ',' && quote.is_none() {
            let v = unquote_yaml_value(&current);
            if !v.is_empty() {
                items.push(v);
            }
            current.clear();
            continue;
        }
        current.push(ch);
    }
    let v = unquote_yaml_value(&current);
    if !v.is_empty() {
        items.push(v);
    }
    items
}

fn unquote_yaml_value(v: &str) -> String {
    let t = js_trim(v);
    strip_one_quote_each_end(t)
}

pub fn strip_one_quote_each_end(t: &str) -> String {
    let mut s = t;
    if s.starts_with('\'') || s.starts_with('"') {
        s = &s[1..];
    }
    if s.ends_with('\'') || s.ends_with('"') {
        s = &s[..s.len() - 1];
    }
    s.to_string()
}

fn project_root_from_workspace_pattern(repo_root: &str, rel_segments: &[&str], raw: &str) -> Option<String> {
    let pattern = normalize_workspace_pattern(raw);
    if pattern.is_empty() || pattern.starts_with('!') {
        return None;
    }
    let segs: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        return None;
    }
    if segs.contains(&"**") {
        return project_root_from_double_star_pattern(repo_root, rel_segments, &segs);
    }
    if rel_segments.len() < segs.len() {
        return None;
    }
    for (i, p) in segs.iter().enumerate() {
        if !segment_matches(p, rel_segments[i]) {
            return None;
        }
    }
    let mut parts = vec![repo_root];
    parts.extend(rel_segments[..segs.len()].iter());
    Some(jsp::join(&parts))
}

fn project_root_from_double_star_pattern(repo_root: &str, rel_segments: &[&str], segs: &[&str]) -> Option<String> {
    let first_glob = segs.iter().position(|s| s.contains('*'));
    let prefix: Vec<&str> = match first_glob {
        None => segs.to_vec(),
        Some(i) => segs[..i].to_vec(),
    };
    if rel_segments.len() < prefix.len() + 1 {
        return None;
    }
    for (i, p) in prefix.iter().enumerate() {
        if !segment_matches(p, rel_segments[i]) {
            return None;
        }
    }
    let mut pp = vec![repo_root];
    pp.extend(prefix.iter());
    let prefix_dir = jsp::join(&pp);
    let mut tp = vec![repo_root];
    tp.extend(rel_segments.iter());
    let target_dir = jsp::join(&tp);
    if let Some(pr) = nearest_package_root_between(repo_root, &target_dir, &prefix_dir) {
        return Some(pr);
    }
    let mut rp = vec![repo_root];
    rp.extend(rel_segments[..prefix.len() + 1].iter());
    Some(jsp::join(&rp))
}

pub fn normalize_workspace_pattern(p: &str) -> String {
    let t = js_trim(p);
    let s = strip_one_quote_each_end(t);
    let s = s.strip_prefix("./").unwrap_or(&s).to_string();
    s.trim_end_matches('/').to_string()
}

fn segment_matches(pattern_segment: &str, rel_segment: &str) -> bool {
    if pattern_segment == "*" {
        return true;
    }
    if !pattern_segment.contains('*') {
        return pattern_segment == rel_segment;
    }
    let mut re = String::from("^");
    for c in pattern_segment.chars() {
        if c == '*' {
            re.push_str("[^/]*");
        } else {
            re.push_str(&regex::escape(&c.to_string()));
        }
    }
    re.push('$');
    Regex::new(&re).map(|r| r.is_match(rel_segment)).unwrap_or(false)
}

// ─── extractSectionValue / extractTopology ─────────────────────────────────

pub fn extract_section_value(system: Option<&str>, heading: &str) -> Option<String> {
    let system = system?;
    if system.is_empty() {
        return None;
    }
    let inline_re = Regex::new(&format!(r"(?i)^##\s+{}\s*:\s*(.+?)\s*$", regex::escape(heading))).ok()?;
    let heading_re = Regex::new(&format!(r"(?i)^##\s+{}\s*$", regex::escape(heading))).ok()?;
    let lines: Vec<&str> = system.split('\n').collect();
    for i in 0..lines.len() {
        let line = js_trim(lines[i]);
        if let Some(c) = inline_re.captures(line) {
            let v = js_trim(&c[1]);
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
        if heading_re.is_match(line) {
            for j in i + 1..lines.len() {
                let next = js_trim(lines[j]);
                if is_heading_line(next) {
                    return None;
                }
                if !next.is_empty() {
                    return Some(next.to_string());
                }
            }
        }
    }
    None
}

fn is_heading_line(s: &str) -> bool {
    let hashes = s.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return false;
    }
    s[hashes..].chars().next().map(|c| c.is_whitespace()).unwrap_or(false)
}

pub fn extract_topology(system: Option<&str>) -> Option<String> {
    let raw = extract_section_value(system, "Topology")?;
    let cleaned = js_trim(&raw)
        .trim_matches(|c: char| matches!(c, '`' | '"' | '\'' | '*'))
        .to_ascii_lowercase();
    if VALID_TOPOLOGIES.contains(&cleaned.as_str()) {
        Some(cleaned)
    } else {
        None
    }
}

// ─── hasBackendImplementation ──────────────────────────────────────────────

static RE_BACKEND_SOURCE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?-u:\b)(?:express|fastify|Hono|Koa|FastAPI|Flask|Django|createServer|PrismaClient|drizzle|router\.(?:get|post|put|delete)|app\.(?:get|post|put|delete|listen)|@Controller|@Get|@Post)(?-u:\b)|CREATE\s+TABLE|SELECT\s+").unwrap()
});

fn js_slice_utf16(s: &str, n: usize) -> &str {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        let l = c.len_utf16();
        if units + l > n {
            return &s[..i];
        }
        units += l;
    }
    s
}

/// Bounded scan to detect whether `project_root` already has a v1 backend implementation.
pub fn has_backend_implementation(project_root: &str) -> bool {
    if project_root.is_empty() {
        return false;
    }
    let root = jsp::resolve(project_root, &[]);
    if read_json(&jsp::join(&[&root, "package.json"])).is_some_and(|pkg| has_backend_js_dependency(&pkg)) {
        return true;
    }
    if BACKEND_ENTRY_PATHS.iter().any(|rel| exists(&jsp::join(&[&root, rel]))) {
        return true;
    }
    let mut queue: std::collections::VecDeque<(String, usize)> = std::collections::VecDeque::new();
    for rel in BACKEND_SOURCE_DIRS {
        let dir = jsp::join(&[&root, rel]);
        if exists(&dir) {
            queue.push_back((dir, 0));
        }
    }
    let mut scanned: usize = 0;
    let inspect = |file_path: &str, scanned: &mut usize| -> bool {
        let base = jsp::basename(file_path);
        if is_v1_backend_artifact_name(&base) {
            return true;
        }
        let ext = jsp::extname(&base).to_ascii_lowercase();
        if !BACKEND_JS_EXTENSIONS.contains(&ext.as_str()) {
            return false;
        }
        let n = *scanned;
        *scanned += 1;
        if n >= BACKEND_SCAN_FILE_LIMIT {
            return false;
        }
        let Some(raw) = safe_read(file_path) else { return false };
        let body = js_slice_utf16(&raw, 64 * 1024);
        RE_BACKEND_SOURCE.is_match(body)
    };

    if let Some(entries) = read_dir_entries(&root) {
        for e in entries {
            if e.is_file && inspect(&jsp::join(&[&root, &e.name]), &mut scanned) {
                return true;
            }
        }
    }
    while let Some((dir, depth)) = queue.pop_front() {
        if scanned >= BACKEND_SCAN_FILE_LIMIT {
            break;
        }
        let Some(entries) = read_dir_entries(&dir) else { continue };
        for e in entries {
            if e.is_dir {
                if depth >= BACKEND_SCAN_DEPTH_LIMIT
                    || e.name.starts_with('.')
                    || WORKSPACE_DISCOVERY_IGNORED_DIRS.contains(&e.name.as_str())
                {
                    continue;
                }
                queue.push_back((jsp::join(&[&dir, &e.name]), depth + 1));
            } else if e.is_file && inspect(&jsp::join(&[&dir, &e.name]), &mut scanned) {
                return true;
            }
            if scanned >= BACKEND_SCAN_FILE_LIMIT {
                break;
            }
        }
    }
    false
}

#[cfg(test)]
mod backend_target_tests {
    use super::*;

    struct Tmp(std::path::PathBuf);
    impl Tmp {
        fn new(tag: &str) -> Self {
            let p = std::env::temp_dir().join(format!(
                "platypus-backend-targets-{}-{}-{}",
                tag,
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
            ));
            std::fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
        fn root(&self) -> String {
            self.0.to_string_lossy().into_owned()
        }
        fn put(&self, rel: &str, body: &str) {
            let abs = self.0.join(rel);
            std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
            std::fs::write(abs, body).unwrap();
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn env() -> Env {
        Env::from([
            ("HOME".to_string(), "/nonexistent-platypus-home".to_string()),
            ("USERPROFILE".to_string(), "/nonexistent-platypus-home".to_string()),
        ])
    }

    fn monorepo(t: &Tmp) {
        t.put("package.json", r#"{"name":"mono","private":true,"workspaces":["apps/*","services/*","packages/*"]}"#);
        t.put("apps/web/package.json", r#"{"name":"web","dependencies":{"next":"15.0.0","react":"19.0.0"}}"#);
        t.put("apps/web/app/page.tsx", "export default function Page() { return null; }\n");
        t.put("apps/api/package.json", r#"{"name":"api","dependencies":{"hono":"4.0.0"}}"#);
        t.put("apps/api/src/index.ts", "export {};\n");
        t.put("services/billing/pyproject.toml", "[project]\nname = \"billing\"\n");
        t.put("services/billing/main.py", "from fastapi import FastAPI\n");
        t.put("services/schema/prisma/schema.prisma", "datasource db { provider = \"postgresql\" }\n");
        t.put("packages/ui/package.json", r#"{"name":"@m/ui","peerDependencies":{"react":"^19"}}"#);
        t.put("packages/tsconfig/package.json", r#"{"name":"@m/tsconfig"}"#);
    }

    fn paths(cands: &[TargetCandidate]) -> Vec<&str> {
        cands.iter().map(|c| c.path.as_str()).collect()
    }

    #[test]
    fn backend_signal_matches_strict_v1_ecosystems_and_ignores_frontend_or_v2() {
        let t = Tmp::new("signal");
        monorepo(&t);
        t.put("services/go-svc/go.mod", "module example.com/go-svc\n");
        t.put("services/go-svc/main.go", "package main\n");
        t.put("services/documented/SYSTEM.md", "# S\n");
        let r = t.root();
        let at = |rel: &str| jsp::join(&[&r, rel]);

        assert!(has_backend_signal(&at("apps/api")));
        assert!(has_backend_signal(&at("services/billing")));
        assert!(has_backend_signal(&at("services/schema")));
        assert!(has_backend_signal(&at("services/documented")));
        // Frontend, tooling, and v2-only Go workspaces are excluded by strict v1 signals.
        assert!(!has_backend_signal(&at("apps/web")));
        assert!(!has_backend_signal(&at("packages/ui")));
        assert!(!has_backend_signal(&at("packages/tsconfig")));
        assert!(!has_backend_signal(&at("services/go-svc")));
    }

    #[test]
    fn selection_offers_backend_workspaces_and_counts_the_rest() {
        let t = Tmp::new("filter");
        monorepo(&t);
        let (cands, skipped) = discover_backend_target_candidates(&t.root(), &env());
        assert_eq!(paths(&cands), ["apps/api", "services/billing", "services/schema"]);
        assert_eq!(skipped, 3);
        assert_eq!(discover_target_candidates(&t.root(), &env()).len(), 6);
        let sel = resolve_target_selection(&t.root(), &TargetOptions::default(), &env()).unwrap();
        assert_eq!((sel.target_candidates.len(), sel.skipped_non_backend), (3, 3));
    }

    #[test]
    fn coexistence_ignores_impeccable_product_and_design_files() {
        let t = Tmp::new("coexist");
        t.put("PRODUCT.md", "# Frontend Product\n\n## Platform\nweb\n");
        t.put("DESIGN.md", "# Frontend Design\n");
        t.put("src/App.tsx", "export const App = () => <div/>;\n");
        let ctx = load_context(&t.root(), &TargetOptions::default(), &env());
        assert!(!ctx.has_system);
        assert!(!ctx.has_architecture);
        assert!(ctx.system_path.is_none());
        assert!(ctx.architecture_path.is_none());
        assert!(!ctx.has_backend_implementation);

        t.put("SYSTEM.md", "# Backend\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\nmodular-monolith\n");
        t.put("ARCHITECTURE.md", "---\ntopology: modular-monolith\n---\n# Arch\n");
        let ctx2 = load_context(&t.root(), &TargetOptions::default(), &env());
        assert!(ctx2.has_system);
        assert!(ctx2.has_architecture);
        assert_eq!(ctx2.system_path.as_deref(), Some("SYSTEM.md"));
        assert_eq!(ctx2.architecture_path.as_deref(), Some("ARCHITECTURE.md"));
        assert_eq!(ctx2.topology.as_deref(), Some("modular-monolith"));
    }

    #[test]
    fn extract_topology_validates_known_values() {
        assert_eq!(extract_topology(Some("## Topology\nmodular-monolith\n")).as_deref(), Some("modular-monolith"));
        assert_eq!(extract_topology(Some("## Topology: `event-driven`\n")).as_deref(), Some("event-driven"));
        assert_eq!(extract_topology(Some("## Topology\nunknown-mesh\n")), None);
    }
}
