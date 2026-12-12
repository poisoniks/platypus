//! The foundations a backend project's own files can settle: one bounded walk
//! of the root, then a check per item. Each check answers `Checked`,
//! `Failing`, or nothing (not sent) when the files can't prove either way.
//!
//! Every file is reached through a [`Source`]: the CLI's reads a checkout
//! (`platypus foundations`), and [`ListingScan`] accepts a repository's tree
//! listing and streamed blobs for hosts without a filesystem. Nothing here
//! touches the filesystem, a process, a thread or the clock.

use regex::Regex;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::OnceLock;

mod listing;
pub use listing::{scan_listing, ListingOptions, ListingScan, Outcome};

pub const MAX_FILES: usize = 20_000;
pub const MAX_ENTRIES: usize = 100_000;
const MAX_WHOLE_BYTES: usize = 4 * 1024 * 1024;
const MAX_WHOLE_FILES: usize = 128;
const MAX_SECRET_BYTES: u64 = 256 * 1024 * 1024;
const MAX_READS: usize = 6_000;
pub const MAX_BYTES: u64 = 512 * 1024;
pub const MAX_FILE: u64 = 2 * 1024 * 1024;
const GIANT_LINES: usize = 1_000;
const MAX_SECRET_READS: usize = 20_000;

const SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "dist",
    "build",
    "target",
    "vendor",
    ".next",
    ".svelte-kit",
    ".nuxt",
    ".output",
    "out",
    "coverage",
    "__pycache__",
    ".venv",
    "venv",
    ".turbo",
    ".cache",
    ".vercel",
    ".netlify",
    ".astro",
    ".parcel-cache",
    "bower_components",
    "Pods",
    ".gradle",
    "storybook-static",
    "public/build",
];
const HIDDEN_KEPT: &[&str] = &[
    ".github",
    ".circleci",
    ".gitlab",
    ".renovaterc",
];

pub trait Source {
    fn files(&self) -> (Vec<String>, bool);
    fn read(&self, path: &str) -> Option<Vec<u8>>;
    fn file_facts(&self, path: &str) -> FactRead {
        let Some(bytes) = self.read(path) else {
            return FactRead::Unreadable;
        };
        let Some(text) = text_of(bytes) else {
            return FactRead::Unreadable;
        };
        FactRead::Present(FileFacts::from_text(path, &text))
    }
    fn secret_read(&self, path: &str, left: u64) -> SecretRead {
        let Some(bytes) = self.read_whole(path, left.saturating_add(1)) else {
            return SecretRead::Skipped { read_bytes: 0 };
        };
        let head = &bytes[..bytes.len().min(8192)];
        if head.contains(&0) {
            return SecretRead::Skipped {
                read_bytes: head.len() as u64,
            };
        }
        let read_bytes = bytes.len() as u64;
        if read_bytes > left {
            return SecretRead::OverBudget { read_bytes };
        }
        let text = String::from_utf8_lossy(&bytes);
        SecretRead::Text {
            read_bytes,
            facts: SecretFacts::from_text(path, &text),
        }
    }
    fn read_whole(&self, path: &str, limit: u64) -> Option<Vec<u8>>;
    fn tracked(&self) -> Tracked;
    fn top(&self) -> Option<Box<dyn Source + '_>> {
        None
    }
    fn prefetch(&self, _path: &str) {}
}

#[derive(Clone, Debug, Default)]
pub enum FactRead {
    Missing,
    #[default]
    Unreadable,
    Present(FileFacts),
}

#[derive(Clone, Debug)]
pub struct SecretFact {
    line: usize,
    kind: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct SecretFacts {
    bytes: u64,
    nul_at: Option<usize>,
    firebase: bool,
    env_lines: Vec<usize>,
    hits: Vec<SecretFact>,
}

impl SecretFacts {
    fn from_text(path: &str, text: &str) -> Self {
        let bytes = text.len() as u64;
        let nul_at = text.as_bytes().iter().take(8192).position(|b| *b == 0);
        let mut facts = SecretFacts {
            bytes,
            nul_at,
            firebase: matches!(
                name(path),
                "google-services.json" | "GoogleService-Info.plist"
            ) || ["authDomain", "firebaseapp.com", "messagingSenderId"]
                .iter()
                .any(|marker| text.contains(marker)),
            env_lines: if is_env_file(name(path)) {
                secret_env_lines(text).into_iter().take(5).collect()
            } else {
                Vec::new()
            },
            hits: Vec::new(),
        };
        let mut line = 1usize;
        let mut at = 0usize;
        for matched in secrets_regex().find_iter(text) {
            line += text[at..matched.start()].matches('\n').count();
            at = matched.start();
            if facts.firebase && matched.as_str().starts_with("AIza") {
                continue;
            }
            if !matched.as_str().starts_with("-----") && is_placeholder(matched.as_str()) {
                continue;
            }
            if facts.hits.len() < 5 {
                facts.hits.push(SecretFact {
                    line,
                    kind: secret_kind(matched.as_str()).unwrap_or("key"),
                });
            }
        }
        facts
    }

    fn estimated_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.env_lines.capacity() * std::mem::size_of::<usize>()
            + self.hits.capacity() * std::mem::size_of::<SecretFact>()
    }
}

#[derive(Clone, Debug)]
pub enum SecretRead {
    Missing,
    Skipped { read_bytes: u64 },
    OverBudget { read_bytes: u64 },
    Text { read_bytes: u64, facts: SecretFacts },
}

#[derive(Clone, Debug, Default)]
pub struct FileFacts {
    whole: Option<Rc<str>>,
    bytes: usize,
    inline_ignore: bool,
    ci_test: bool,
    ci_trigger: bool,
    ci_unknown: bool,
    deps: BTreeSet<String>,
    package_valid: bool,
    package_library: bool,
    package_renovate: bool,
    scripts: BTreeSet<String>,
    package_dependencies: BTreeSet<String>,
    captures_errors: bool,
    has_health_endpoint: bool,
    has_healthcheck_docker: bool,
    has_structured_logger: bool,
    has_unstructured_log: bool,
    giant_lines: Option<usize>,
    generated: bool,
    migration_seen: bool,
    migration_missing: bool,
}

impl FileFacts {
    fn estimated_bytes(&self) -> usize {
        let set_bytes = |values: &BTreeSet<String>| {
            values
                .iter()
                .map(|value| value.capacity() + std::mem::size_of::<String>() + 32)
                .sum::<usize>()
        };
        std::mem::size_of::<Self>()
            + self.whole.as_ref().map_or(0, |text| text.len())
            + set_bytes(&self.deps)
            + set_bytes(&self.scripts)
            + set_bytes(&self.package_dependencies)
    }

    fn from_text(path: &str, text: &str) -> Self {
        let sample_len = text.len().min(MAX_BYTES as usize);
        let text = String::from_utf8_lossy(&text.as_bytes()[..sample_len]);
        let text = text.as_ref();
        let evidence = evidence_text(path, text);
        let mut facts = Self {
            bytes: text.len(),
            inline_ignore: text.contains("platypus-disable")
                || text.contains("platypus-ignore"),
            ..Self::default()
        };

        let n = name(path);
        let lower_name = n.to_ascii_lowercase();
        if n == "package.json" && path.matches('/').count() <= 2 {
            if let Ok(value) = serde_json::from_str::<Value>(text) {
                for key in ["dependencies", "devDependencies", "peerDependencies"] {
                    if let Some(object) = value.get(key).and_then(Value::as_object) {
                        facts.deps.extend(object.keys().cloned());
                        facts.package_dependencies.extend(object.keys().cloned());
                    }
                }
                if path == "package.json" {
                    if let Some(scripts) = value.get("scripts").and_then(Value::as_object) {
                        facts.scripts.extend(scripts.keys().cloned());
                    }
                }
                facts.package_library = ["main", "exports", "bin"]
                    .iter()
                    .any(|k| value.get(*k).is_some());
                facts.package_renovate = value.get("renovate").is_some();
                facts.package_valid = true;
            }
        }
        if matches!(
            n,
            "requirements.txt"
                | "pyproject.toml"
                | "Pipfile"
                | "Gemfile"
                | "go.mod"
                | "Cargo.toml"
                | "composer.json"
        ) {
            for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || "-_/@.".contains(c))) {
                if !word.is_empty() {
                    facts
                        .deps
                        .insert(format!("{n}:{}", word.to_ascii_lowercase()));
                }
            }
        }

        static CAPTURE: OnceLock<Regex> = OnceLock::new();
        let capture = re(
            &CAPTURE,
            r#"\bSentry\.init\s*\(|\bsentry_sdk\.init\s*\(|\bcaptureException\s*\(|\bcapture_exception\s*\(|\bcapture_exceptions["']?\s*[:=]\s*(?:true|True|\{)|\.ingest\.(?:[a-z]{2}\.)?sentry\.io\b|\bnewrelic\.(?:agent|noticeError)\b|\bddtrace\b|\bDD_TRACE_ENABLED\b|\bNodeSDK\b|\bRollbar\s*\(|\bhoneybadger\.(?:configure|notify)\b|\bBugsnag\.start\b"#,
        );
        facts.captures_errors = capture.is_match(&evidence);

        if lower_name == "dockerfile"
            || lower_name.starts_with("dockerfile.")
            || lower_name == "containerfile"
            || lower_name.starts_with("containerfile.")
        {
            static DOCKER_HEALTH: OnceLock<Regex> = OnceLock::new();
            facts.has_healthcheck_docker =
                re(&DOCKER_HEALTH, r"(?im)^\s*HEALTHCHECK\b").is_match(&evidence);
        }

        if BACKEND_CODE_EXTS.contains(&ext(path)) && !is_test_path(path) && !is_minified(path) {
            static HEALTH_ROUTE: OnceLock<Regex> = OnceLock::new();
            static STRUCT_LOG: OnceLock<Regex> = OnceLock::new();
            static UNSTRUCT_JS: OnceLock<Regex> = OnceLock::new();
            static UNSTRUCT_PY: OnceLock<Regex> = OnceLock::new();
            facts.has_health_endpoint = re(
                &HEALTH_ROUTE,
                r#"(?i)["'`]/(?:api/)?(?:v\d+/)?(?:_?(?:healthz?|readyz?|livez?|health-?check|readiness|liveness))(?:[/?#"']|$)"#,
            )
            .is_match(&evidence);
            facts.has_structured_logger = re(
                &STRUCT_LOG,
                r#"\bpino\s*\(|\bwinston\.createLogger\b|\bstructlog\.(?:configure|get_logger)\b|\bJsonFormatter\b|\bjsonlogger\b|\blogging\.config\.dictConfig\b"#,
            )
            .is_match(&evidence);
            facts.has_unstructured_log = if ext(path) == "py" {
                re(&UNSTRUCT_PY, r"(?-u:\b)print\s*\(").is_match(&evidence)
            } else {
                re(&UNSTRUCT_JS, r"\bconsole\.(?:log|warn|error|info|debug)\s*\(")
                    .is_match(&evidence)
            };
        }

        facts.giant_lines = Some(text.lines().count());
        let head = text
            .lines()
            .take(5)
            .collect::<Vec<_>>()
            .join("\n")
            .to_ascii_lowercase();
        facts.generated = head.contains("@generated")
            || head.contains("do not edit")
            || head.contains("auto-generated")
            || head.contains("autogenerated");

        let lower_path = path.to_ascii_lowercase();
        if lower_path.ends_with(".up.sql") {
            facts.migration_seen = true;
        } else if matches!(
            ext(path),
            "rb" | "php" | "js" | "ts" | "cjs" | "mjs" | "sql" | "py"
        ) {
            facts.migration_seen = false;
        }
        if ext(path) == "rb" && lower_path.contains("db/migrate/") {
            facts.migration_seen = true;
            facts.migration_missing = !(text.contains("def change") || text.contains("def down"));
        } else if ext(path) == "php"
            && lower_path.contains("migrations/")
            && text.contains("function up")
        {
            facts.migration_seen = true;
            facts.migration_missing = !text.contains("function down");
        } else if ["js", "ts", "cjs", "mjs"].contains(&ext(path))
            && lower_path.contains("migrations/")
        {
            static UP: OnceLock<Regex> = OnceLock::new();
            static DOWN: OnceLock<Regex> = OnceLock::new();
            let up = re(
                &UP,
                r"\b(exports\.up|function\s+up|async\s+up\s*\(|\bup\s*[:=]\s*(async\s*)?(\(|function)|public\s+async\s+up\s*\()",
            );
            let down = re(
                &DOWN,
                r"\b(exports\.down|function\s+down|async\s+down\s*\(|\bdown\s*[:=]\s*(async\s*)?(\(|function)|public\s+async\s+down\s*\()",
            );
            facts.migration_seen = up.is_match(text);
            facts.migration_missing = facts.migration_seen && !down.is_match(text);
        } else if ext(path) == "py"
            && (lower_path.contains("alembic/versions/") || lower_path.contains("migrations/versions/"))
        {
            static PY_UP: OnceLock<Regex> = OnceLock::new();
            static PY_DOWN_HEADER: OnceLock<Regex> = OnceLock::new();
            static PY_DOWN_STUB: OnceLock<Regex> = OnceLock::new();
            let up = re(&PY_UP, r"(?m)^\s*def\s+upgrade\s*\(");
            let down_header = re(&PY_DOWN_HEADER, r"(?m)^\s*def\s+downgrade\s*\(");
            let down_stub = re(
                &PY_DOWN_STUB,
                r"(?ms)^\s*def\s+downgrade\s*\([^)]*\)[^:]*:\s*(?:#[^\n]*\n|\s)*(?:pass\b|raise\s+NotImplementedError\b)",
            );
            facts.migration_seen = up.is_match(&evidence);
            facts.migration_missing = facts.migration_seen
                && (!down_header.is_match(&evidence) || down_stub.is_match(&evidence));
        } else if ext(path) == "sql"
            && !lower_path.ends_with(".up.sql")
            && !lower_path.ends_with(".down.sql")
        {
            let marker = if text.contains("-- migrate:up") {
                Some("-- migrate:down")
            } else if text.contains("-- +goose Up") {
                Some("-- +goose Down")
            } else {
                None
            };
            if let Some(marker) = marker {
                facts.migration_seen = true;
                let body = text.split(marker).nth(1).unwrap_or("");
                facts.migration_missing = !body
                    .lines()
                    .map(str::trim)
                    .any(|l| !l.is_empty() && !l.starts_with("--"));
            }
        }

        let ci_file = (path.starts_with(".github/workflows/")
            && matches!(ext(path), "yml" | "yaml"))
            || matches!(
                path,
                ".gitlab-ci.yml"
                    | ".circleci/config.yml"
                    | "bitbucket-pipelines.yml"
                    | "azure-pipelines.yml"
            );
        if ci_file {
            static CI_TEST: OnceLock<Regex> = OnceLock::new();
            static CI_TRIGGER: OnceLock<Regex> = OnceLock::new();
            let test = re(
                &CI_TEST,
                r#"(?m)(?:^|&&|;|\|\|)[ \t]*['"]?(?:(?:bundle[ \t]+exec)[ \t]+)?(?:\./)?(?:\b(npm|pnpm|yarn|bun)\s+(?:(?:-r|--filter\s+\S+)\s+)?(run\s+)?test\b|\bnpm\s+t\b|\b(npx|pnpx|bunx)\s+(vitest|jest|playwright|mocha|ava)\b|\bvitest\b|\bjest\b|\bplaywright\s+test\b|\bpytest\b|\bcargo\s+(test|nextest)\b|\bgo\s+test\b|\brspec\b|\bphpunit\b|\bpest\b|\bmix\s+test\b|\bdeno\s+test\b|\bgradlew?\s+(test|check)\b|\bmvnw?\b.*\b(test|verify)\b|\bdotnet\s+test\b|\b(turbo|nx)\s+(run\s+)?test\b|\b(make|just)\s+(test|check)\b|\bnode\s+--test\b|\byarn\s+workspaces\b[^\n]*\btest\b|\bnx\s+run-many\b[^\n]*\s(?:-t|--target[= ])\s*test\b|\bbin/rails\s+test\b|\brake\s+(test|spec)\b|\btox\b|\bnox\b|\bswift\s+test\b|\bflutter\s+test\b)"#,
            );
            let trigger = re(&CI_TRIGGER, r"\b(push|pull_request|pull_request_target)\b");
            let ci = evidence_text(path, text);
            let commands = ci_commands(&ci);
            let unknown = ci.lines().any(|l| {
                (l.contains("uses:")
                    && !l.contains("actions/checkout@")
                    && !l.contains("actions/setup-"))
                    || l.trim_start().starts_with("- task:")
            }) || !ci_known_non_test_commands(&commands);
            facts.ci_test = test.is_match(&commands);
            facts.ci_trigger = !path.starts_with(".github/")
                || trigger.is_match(ci.split("\njobs:").next().unwrap_or(&ci));
            facts.ci_unknown = unknown;
        }

        if whole_candidate(path) {
            facts.whole = Some(Rc::from(text));
        }
        facts
    }
}

fn whole_candidate(path: &str) -> bool {
    let n = name(path);
    let depth = path.matches('/').count();
    depth == 0
        && matches!(
            n.to_ascii_lowercase().as_str(),
            "readme" | "readme.md" | "readme.markdown" | "readme.txt" | "readme.rst"
        )
}

pub enum Tracked {
    NotRepo,
    Failed,
    Unscanned,
    Files { files: Vec<String>, complete: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
    Other,
}

pub const TOP_CONFIG: &[&str] = &[
    ".gitlab-ci.yml",
    ".circleci/config.yml",
    "bitbucket-pipelines.yml",
    "azure-pipelines.yml",
    ".github/dependabot.yml",
    ".github/dependabot.yaml",
    "renovate.json",
    "renovate.json5",
    ".renovaterc",
    ".renovaterc.json",
    ".github/renovate.json",
    ".github/renovate.json5",
    ".gitlab/renovate.json",
    ".snyk",
];

pub fn walk(
    mut list: impl FnMut(&str, usize) -> Option<Vec<(String, Kind)>>,
) -> (Vec<String>, bool) {
    let mut files = Vec::new();
    let mut truncated = false;
    let mut stack = vec![String::new()];
    let mut seen = 0usize;
    'walk: while let Some(dir) = stack.pop() {
        let Some(entries) = list(&dir, MAX_ENTRIES - seen + 1) else {
            continue;
        };
        if seen + entries.len() > MAX_ENTRIES {
            truncated = true;
            break 'walk;
        }
        seen += entries.len();
        let mut subdirs = Vec::new();
        for (n, kind) in entries {
            let rel = if dir.is_empty() {
                n.clone()
            } else {
                format!("{dir}/{n}")
            };
            match kind {
                Kind::Dir => {
                    let hidden = n.starts_with('.') && !HIDDEN_KEPT.contains(&n.as_str());
                    if !hidden
                        && !SKIP_DIRS.contains(&n.as_str())
                        && !SKIP_DIRS.contains(&rel.as_str())
                    {
                        subdirs.push(rel);
                    }
                }
                Kind::File => {
                    if files.len() >= MAX_FILES {
                        truncated = true;
                        break 'walk;
                    }
                    files.push(rel);
                }
                Kind::Other => {}
            }
        }
        stack.extend(subdirs.into_iter().rev());
    }
    files.sort();
    (files, truncated)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Checked,
    Failing,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Checked => "checked",
            State::Failing => "failing",
        }
    }
}

pub struct SecretHit {
    pub file: String,
    pub line: usize,
    pub kind: &'static str,
}

#[derive(Default)]
pub struct Report {
    pub items: BTreeMap<&'static str, State>,
    pub secrets: Vec<SecretHit>,
    pub giant_files: Vec<(String, usize)>,
    pub empty: bool,
    pub inline_ignores: bool,
    pub incomplete: bool,
}

struct Project<'a> {
    src: &'a dyn Source,
    files: Vec<String>,
    truncated: bool,
    reads: std::cell::Cell<usize>,
    read_capped: std::cell::Cell<bool>,
    missing: std::cell::RefCell<std::collections::HashSet<String>>,
    facts: std::cell::RefCell<std::collections::HashMap<String, Option<Rc<FileFacts>>>>,
    whole_files: std::cell::Cell<usize>,
    whole_bytes: std::cell::Cell<usize>,
    root_deps: BTreeSet<String>,
    deps: BTreeSet<String>,
    scripts: BTreeSet<String>,
    has_package_json: bool,
    package_renovate: bool,
    has_manifest: bool,
}

pub fn scan(src: &dyn Source) -> Report {
    let (files, truncated) = src.files();
    let mut p = Project::new(src, files, truncated);
    let mut r = Report {
        empty: p.files.is_empty() && !p.truncated,
        ..Report::default()
    };
    if r.empty {
        return r;
    }
    p.load_manifests();
    let top = src.top();
    let top_config = top.as_deref().map(|t| Project::new(t, t.files().0, false));
    let mut put = |id: &'static str, s: Option<State>| {
        if let Some(s) = s {
            r.items.insert(id, s);
        }
    };
    let ci = match &top_config {
        Some(t) if t.ci_runs_tests() != Some(State::Failing) => t.ci_runs_tests(),
        _ => p.ci_runs_tests(),
    };
    put("ci-runs-tests", ci.filter(|_| !p.notes_only()));
    let configured = p.dependency_configured()
        || top_config
            .as_ref()
            .is_some_and(|t| t.dependency_configured());
    put(
        "dependency-scanning",
        if configured {
            Some(State::Checked)
        } else {
            p.has_manifest.then_some(State::Failing)
        },
    );
    put("infrastructure-as-code", p.infrastructure_as_code());
    put(
        "readme-runs",
        p.readme_runs()
            .filter(|_| top.is_none() || p.readme().is_some()),
    );
    put("reversible-migrations", p.reversible_migrations());
    put("health-endpoints", p.health_endpoints());
    put("structured-logging", p.structured_logging());
    put("error-tracking", p.error_tracking());
    r.inline_ignores = p.inline_ignores_hint();
    let (giant, giant_state) = p.giant_files();
    put("no-giant-files", giant_state);
    r.giant_files = giant;
    if p.read_capped.get() || p.truncated {
        const FOUND_PASS: &[&str] = &[
            "ci-runs-tests",
            "dependency-scanning",
            "infrastructure-as-code",
            "health-endpoints",
            "structured-logging",
            "error-tracking",
        ];
        const FOUND_FAIL: &[&str] = &[
            "secrets-out-of-repo",
            "no-giant-files",
            "reversible-migrations",
        ];
        r.items.retain(|id, s| match s {
            State::Checked => FOUND_PASS.contains(id),
            State::Failing => FOUND_FAIL.contains(id),
        });
    }
    let (secrets, secret_state, walked) = p.secrets();
    let incomplete = walked && (p.read_capped.get() || p.truncated);
    if let Some(s) = secret_state.filter(|s| !incomplete || *s == State::Failing) {
        r.items.insert("secrets-out-of-repo", s);
    }
    r.secrets = secrets;
    r.incomplete = p.read_capped.get() || p.truncated;
    r
}

fn ext(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 => &name[i + 1..],
        _ => "",
    }
}

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("valid pattern"))
}

const BACKEND_CODE_EXTS: &[&str] = &["ts", "mts", "cts", "js", "mjs", "cjs", "py"];
const BACKEND_TARGET_EXTS: &[&str] = &[
    "ts", "mts", "cts", "js", "mjs", "cjs", "py", "sql", "prisma", "graphql", "gql",
];

impl<'a> Project<'a> {
    fn new(src: &'a dyn Source, files: Vec<String>, truncated: bool) -> Project<'a> {
        Project {
            src,
            files,
            truncated,
            reads: Default::default(),
            read_capped: Default::default(),
            missing: Default::default(),
            facts: Default::default(),
            whole_files: Default::default(),
            whole_bytes: Default::default(),
            root_deps: BTreeSet::new(),
            deps: BTreeSet::new(),
            scripts: BTreeSet::new(),
            has_package_json: false,
            package_renovate: false,
            has_manifest: false,
        }
    }

    fn inline_ignores_hint(&self) -> bool {
        let mut files = self
            .files
            .iter()
            .filter(|f| BACKEND_TARGET_EXTS.contains(&ext(f)));
        while let Some(f) = files.next() {
            let Some(fact) = self.fact(f) else {
                self.prefetch_after(f, files);
                return true;
            };
            if fact.inline_ignore {
                return true;
            }
        }
        false
    }

    fn prefetch_after<'f>(&self, blocked: &str, rest: impl Iterator<Item = &'f String>) {
        if !self.missing.borrow().contains(blocked) {
            return;
        }
        let left = MAX_READS.saturating_sub(self.reads.get());
        for f in rest.filter(|f| !self.facts.borrow().contains_key(f.as_str())).take(left) {
            self.src.prefetch(f.as_str());
        }
    }

    fn has(&self, rel: &str) -> bool {
        self.files.binary_search_by(|f| f.as_str().cmp(rel)).is_ok()
    }

    fn any(&self, mut f: impl FnMut(&str) -> bool) -> bool {
        self.files.iter().any(|p| f(p))
    }

    fn fact(&self, rel: &str) -> Option<Rc<FileFacts>> {
        if let Some(hit) = self.facts.borrow().get(rel) {
            return hit.clone();
        }
        if self.reads.get() >= MAX_READS {
            self.read_capped.set(true);
            return None;
        }
        self.reads.set(self.reads.get() + 1);
        match self.src.file_facts(rel) {
            read @ (FactRead::Missing | FactRead::Unreadable) => {
                if matches!(read, FactRead::Missing) {
                    self.missing.borrow_mut().insert(rel.to_string());
                }
                self.facts.borrow_mut().insert(rel.to_string(), None);
                None
            }
            FactRead::Present(mut facts) => {
                let whole_size = facts.whole.as_ref().map_or(0, |text| text.len());
                if whole_size > 0
                    && (self.whole_files.get() >= MAX_WHOLE_FILES
                        || self.whole_bytes.get().saturating_add(whole_size) > MAX_WHOLE_BYTES)
                {
                    facts.whole = None;
                } else if whole_size > 0 {
                    self.whole_files.set(self.whole_files.get() + 1);
                    self.whole_bytes.set(self.whole_bytes.get() + whole_size);
                }
                let facts = Rc::new(facts);
                self.facts
                    .borrow_mut()
                    .insert(rel.to_string(), Some(facts.clone()));
                Some(facts)
            }
        }
    }

    fn read(&self, rel: &str) -> Option<Rc<str>> {
        self.fact(rel)?.whole.clone()
    }

    fn load_manifests(&mut self) {
        let manifests = [
            "Cargo.toml",
            "pyproject.toml",
            "requirements.txt",
            "Pipfile",
            "Gemfile",
            "go.mod",
            "composer.json",
            "pom.xml",
            "build.gradle",
            "build.gradle.kts",
            "mix.exs",
            "package.json",
        ];
        let mut pkgs = Vec::new();
        for f in &self.files {
            let depth = f.matches('/').count();
            if depth > 2 {
                continue;
            }
            if manifests.contains(&name(f)) {
                self.has_manifest = true;
            }
            if name(f) == "package.json" {
                pkgs.push(f.clone());
            }
        }
        for f in pkgs {
            let Some(facts) = self.fact(&f) else { continue };
            self.deps.extend(facts.deps.iter().cloned());
            if f == "package.json" {
                self.root_deps
                    .extend(facts.package_dependencies.iter().cloned());
                self.scripts.extend(facts.scripts.iter().cloned());
            }
            if facts.package_valid {
                self.has_package_json = true;
                self.package_renovate |= facts.package_renovate;
            }
        }
        for f in [
            "requirements.txt",
            "pyproject.toml",
            "Pipfile",
            "Gemfile",
            "go.mod",
            "Cargo.toml",
            "composer.json",
        ] {
            if self.has(f) {
                if let Some(facts) = self.fact(f) {
                    self.deps.extend(facts.deps.iter().cloned());
                }
            }
        }
    }

    fn notes_only(&self) -> bool {
        !self.has_manifest
            && !self.files.is_empty()
            && self.files.iter().all(|f| {
                let n = name(f).to_ascii_lowercase();
                let e = ext(&n);
                let prose = matches!(e, "md" | "markdown" | "txt" | "text" | "rst");
                static PAPERS: OnceLock<Regex> = OnceLock::new();
                let papers = re(
                    &PAPERS,
                    r"^(readme|license|licence|notice|copying|authors|codeowners)(-[a-z0-9.-]+)?(\.(md|markdown|txt|text|rst|lesser|mit|apache|bsd|gpl|lgpl|agpl))?$",
                )
                .is_match(&n);
                prose
                    || papers
                    || n.starts_with('.')
                    || matches!(e, "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "pdf")
            })
    }

    fn any_dep(&self, name: &str) -> bool {
        self.deps.contains(name)
    }

    fn dep_prefix(&self, prefix: &str) -> bool {
        self.deps.iter().any(|d| d.starts_with(prefix))
    }

    fn other_dep(&self, manifest: &str, word: &str) -> bool {
        self.deps.contains(&format!("{manifest}:{word}"))
    }

    fn has_backend_code(&self) -> bool {
        self.any(|f| BACKEND_TARGET_EXTS.contains(&ext(f)) && !is_test_path(f))
    }

    fn is_container_file(f: &str) -> bool {
        let lower = name(f).to_ascii_lowercase();
        lower == "dockerfile"
            || lower.starts_with("dockerfile.")
            || lower == "containerfile"
            || lower.starts_with("containerfile.")
    }

    fn has_backend_server_evidence(&self) -> bool {
        const JS_SERVERS: &[&str] = &[
            "express", "fastify", "hono", "koa", "@nestjs/core", "@hapi/hapi", "elysia", "next",
            "@apollo/server", "apollo-server", "graphql-yoga",
        ];
        const PY_SERVERS: &[&str] = &[
            "fastapi", "flask", "django", "starlette", "aiohttp", "tornado", "litestar", "sanic",
        ];
        JS_SERVERS.iter().any(|d| self.any_dep(d))
            || ["requirements.txt", "pyproject.toml", "Pipfile"].iter().any(|m| {
                PY_SERVERS.iter().any(|p| self.other_dep(m, p))
            })
            || self.any(Self::is_container_file)
    }

    fn ci_runs_tests(&self) -> Option<State> {
        if self.notes_only() {
            return None;
        }
        let ci: Vec<&String> = self
            .files
            .iter()
            .filter(|f| {
                (f.starts_with(".github/workflows/") && matches!(ext(f), "yml" | "yaml"))
                    || matches!(
                        f.as_str(),
                        ".gitlab-ci.yml"
                            | ".circleci/config.yml"
                            | "bitbucket-pipelines.yml"
                            | "azure-pipelines.yml"
                    )
            })
            .collect();
        let mut unknown = false;
        let mut ci = ci.into_iter();
        while let Some(f) = ci.next() {
            let Some(facts) = self.fact(f) else {
                self.prefetch_after(f, ci);
                return None;
            };
            unknown |= facts.ci_unknown;
            if facts.ci_test && facts.ci_trigger {
                return Some(State::Checked);
            }
        }
        (!unknown).then_some(State::Failing)
    }

    fn dependency_configured(&self) -> bool {
        [
            ".github/dependabot.yml",
            ".github/dependabot.yaml",
            "renovate.json",
            "renovate.json5",
            ".renovaterc",
            ".renovaterc.json",
            ".github/renovate.json",
            ".github/renovate.json5",
            ".gitlab/renovate.json",
            ".snyk",
        ]
        .iter()
        .any(|f| self.has(f))
            || self.package_renovate
    }

    fn infrastructure_as_code(&self) -> Option<State> {
        if self.notes_only() {
            return None;
        }
        let named = [
            "wrangler.toml",
            "wrangler.jsonc",
            "wrangler.json",
            "vercel.json",
            "netlify.toml",
            "fly.toml",
            "render.yaml",
            "railway.json",
            "railway.toml",
            "app.yaml",
            "serverless.yml",
            "serverless.yaml",
            "Pulumi.yaml",
            "cdk.json",
            "docker-compose.yml",
            "docker-compose.yaml",
            "compose.yml",
            "compose.yaml",
            "Dockerfile",
            "Containerfile",
            "Procfile",
            "Chart.yaml",
            "skaffold.yaml",
            "amplify.yml",
            "firebase.json",
            "apprunner.yaml",
            "nixpacks.toml",
        ];
        let found = self.any(|f| {
            let n = name(f);
            named.contains(&n)
                || n.starts_with("sst.config.")
                || n.starts_with("Dockerfile.")
                || n.starts_with("Containerfile.")
                || ext(f) == "tf"
                || f.starts_with("k8s/")
                || f.starts_with("kubernetes/")
                || f.starts_with("helm/")
        });
        if found {
            return Some(State::Checked);
        }
        let library = self
            .fact("package.json")
            .is_some_and(|facts| facts.package_library)
            || self.has("Cargo.toml")
            || self.has("pyproject.toml")
            || self.has("setup.py")
            || self.has("setup.cfg")
            || self.any(|f| ext(f) == "gemspec");
        if library && !self.has_backend_server_evidence() {
            None
        } else {
            Some(State::Failing)
        }
    }

    fn readme(&self) -> Option<&'static str> {
        [
            "README.md",
            "README",
            "README.markdown",
            "README.rst",
            "README.txt",
            "readme.md",
            "Readme.md",
        ]
        .into_iter()
        .find(|f| self.has(f))
    }

    fn readme_runs(&self) -> Option<State> {
        if self.notes_only() {
            return None;
        }
        Some(self.readme_runs_state())
    }

    fn readme_runs_state(&self) -> State {
        let Some(readme) = self.readme() else {
            return State::Failing;
        };
        let Some(text) = self.read(readme) else {
            return State::Failing;
        };
        let text = readme_commands(&evidence_text(readme, &text));
        static INSTALL: OnceLock<Regex> = OnceLock::new();
        static RUN: OnceLock<Regex> = OnceLock::new();
        static NO_INSTALL: OnceLock<Regex> = OnceLock::new();
        static SCRIPT: OnceLock<Regex> = OnceLock::new();
        let install = re(
            &INSTALL,
            r"(?m)\b(npm|pnpm|yarn|bun)\s+(install|i|ci)\b|^\s*\$?\s*(yarn|pnpm|bun)\s*$|\bpip3?\s+install\b|\bpoetry\s+install\b|\buv\s+sync\b|\bbundle(\s+install)?\s*$|\bbundle\s+install\b|\bcomposer\s+install\b|\bmix\s+deps\.get\b|\bgo\s+mod\s+download\b|\bdeno\s+install\b|\bmake\s+(install|setup|deps)\b|\bbin/setup\b",
        );
        let run = re(
            &RUN,
            r"\b(npm|pnpm|yarn|bun)\s+(run\s+)?(dev|start|serve|preview)\b|\b(npm|pnpm|yarn|bun)\s+run\s+[\w:-]+|\bcargo\s+run\b|\bgo\s+run\b|\bpython3?\s+(-m\s+\S+|\S+\.py)|\bflask\s+run\b|\buvicorn\b|\bmanage\.py\s+runserver\b|\brails\s+s(erver)?\b|\bbin/dev\b|\bdocker[\s-]compose\s+up\b|\bmake\s+(run|dev|start|serve)\b|\bdeno\s+(task|run)\b|\bartisan\s+serve\b|\bmix\s+phx\.server\b|\bnpx\s+[\w@/.-]+",
        );
        let no_install = re(
            &NO_INSTALL,
            r"\bcargo\s+run\b|\bgo\s+run\b|\bdocker[\s-]compose\s+up\b|\bdeno\s+(task|run)\b|\bnpx\s+[\w@/.-]+",
        );
        if !run.is_match(&text) || !(install.is_match(&text) || no_install.is_match(&text)) {
            return State::Failing;
        }
        let script = re(
            &SCRIPT,
            r"\b(npm|pnpm|yarn|bun)\s+run\s+([\w:.-]+)|\b(npm)\s+(start|test)\b|\b(pnpm|yarn)\s+(dev|start|build|preview|serve|lint)\b",
        );
        if self.has_package_json {
            for c in script.captures_iter(&text) {
                let s = c
                    .get(2)
                    .or(c.get(4))
                    .or(c.get(6))
                    .map(|m| m.as_str())
                    .unwrap_or("");
                if !s.is_empty() && !self.scripts.contains(s) {
                    if s == "start" && self.has("server.js") {
                        continue;
                    }
                    return State::Failing;
                }
            }
        }
        State::Checked
    }

    fn reversible_migrations(&self) -> Option<State> {
        let mut seen = 0usize;
        let mut missing = 0usize;
        let in_migrations = |f: &str| {
            f.split('/')
                .any(|s| matches!(s, "migrations" | "migrate" | "db" | "alembic"))
        };
        for f in &self.files {
            if !in_migrations(f) {
                continue;
            }
            let n = name(f);
            match ext(f) {
                "rb" if f.contains("db/migrate/") => {
                    let Some(facts) = self.fact(f) else { continue };
                    if !facts.migration_seen {
                        continue;
                    }
                    seen += 1;
                    if facts.migration_missing {
                        missing += 1;
                    }
                }
                "php" if f.contains("migrations/") => {
                    let Some(facts) = self.fact(f) else { continue };
                    if !facts.migration_seen {
                        continue;
                    }
                    seen += 1;
                    if facts.migration_missing {
                        missing += 1;
                    }
                }
                "js" | "ts" | "cjs" | "mjs" if f.contains("migrations/") => {
                    let Some(facts) = self.fact(f) else { continue };
                    if !facts.migration_seen {
                        continue;
                    }
                    seen += 1;
                    if facts.migration_missing {
                        missing += 1;
                    }
                }
                "py" if f.to_ascii_lowercase().contains("alembic/versions/")
                    || f.to_ascii_lowercase().contains("migrations/versions/") =>
                {
                    let Some(facts) = self.fact(f) else { continue };
                    if !facts.migration_seen {
                        continue;
                    }
                    seen += 1;
                    if facts.migration_missing {
                        missing += 1;
                    }
                }
                "sql" => {
                    if n.ends_with(".up.sql") {
                        seen += 1;
                        let pair = format!("{}.down.sql", &f[..f.len() - ".up.sql".len()]);
                        if !self.has(&pair) {
                            missing += 1;
                        }
                        continue;
                    }
                    if n.ends_with(".down.sql") {
                        continue;
                    }
                    let Some(facts) = self.fact(f) else { continue };
                    if !facts.migration_seen {
                        continue;
                    }
                    seen += 1;
                    if facts.migration_missing {
                        missing += 1;
                    }
                }
                _ => {}
            }
        }
        match (seen, missing) {
            (0, _) => None,
            (_, 0) => Some(State::Checked),
            _ => Some(State::Failing),
        }
    }

    fn health_endpoints(&self) -> Option<State> {
        if self.notes_only() {
            return None;
        }
        let health_deps = [
            "@nestjs/terminus",
            "fastify-healthcheck",
            "@godaddy/terminus",
            "express-healthcheck",
            "lightship",
        ];
        let py_health_deps = ["django-health-check", "py-healthcheck"];
        if health_deps.iter().any(|d| self.any_dep(d))
            || ["requirements.txt", "pyproject.toml", "Pipfile"]
                .iter()
                .any(|m| py_health_deps.iter().any(|d| self.other_dep(m, d)))
        {
            return Some(State::Checked);
        }
        if self.any(|f| {
            let lower = f.to_ascii_lowercase();
            let base = name(&lower);
            !is_test_path(f)
                && (matches!(
                    base,
                    "health.ts"
                        | "health.js"
                        | "health.py"
                        | "healthz.ts"
                        | "healthz.js"
                        | "healthz.py"
                        | "healthcheck.ts"
                        | "healthcheck.js"
                        | "healthcheck.py"
                ) || lower.contains("/health/route.")
                    || lower.contains("/healthz/route.")
                    || lower.contains("api/health."))
        }) {
            return Some(State::Checked);
        }
        let candidates: Vec<&String> = self
            .files
            .iter()
            .filter(|f| {
                Self::is_container_file(f)
                    || (BACKEND_CODE_EXTS.contains(&ext(f)) && !is_test_path(f) && !is_minified(f))
            })
            .collect();
        let mut iter = candidates.into_iter();
        while let Some(f) = iter.next() {
            let Some(facts) = self.fact(f) else {
                if self.missing.borrow().contains(f.as_str()) {
                    self.prefetch_after(f, iter);
                    return None;
                }
                continue;
            };
            if facts.has_healthcheck_docker || facts.has_health_endpoint {
                return Some(State::Checked);
            }
        }
        self.has_backend_server_evidence().then_some(State::Failing)
    }

    fn structured_logging(&self) -> Option<State> {
        if self.notes_only() {
            return None;
        }
        let js_loggers = [
            "pino",
            "winston",
            "bunyan",
            "roarr",
            "tslog",
            "consola",
            "nestjs-pino",
            "@opentelemetry/api-logs",
        ];
        let py_loggers = [
            "structlog",
            "loguru",
            "python-json-logger",
            "aws-lambda-powertools",
            "picologging",
        ];
        if js_loggers.iter().any(|d| self.any_dep(d))
            || ["requirements.txt", "pyproject.toml", "Pipfile"]
                .iter()
                .any(|m| py_loggers.iter().any(|d| self.other_dep(m, d)))
        {
            return Some(State::Checked);
        }
        let candidates: Vec<&String> = self
            .files
            .iter()
            .filter(|f| BACKEND_CODE_EXTS.contains(&ext(f)) && !is_test_path(f) && !is_minified(f))
            .collect();
        let mut unstructured = false;
        let mut iter = candidates.into_iter();
        while let Some(f) = iter.next() {
            let Some(facts) = self.fact(f) else {
                if self.missing.borrow().contains(f.as_str()) {
                    self.prefetch_after(f, iter);
                    return None;
                }
                continue;
            };
            if facts.has_structured_logger {
                return Some(State::Checked);
            }
            unstructured |= facts.has_unstructured_log;
        }
        unstructured.then_some(State::Failing)
    }

    fn error_tracking(&self) -> Option<State> {
        if self.notes_only() || (!self.has_manifest && !self.has_backend_code()) {
            return None;
        }
        let js = [
            "rollbar",
            "dd-trace",
            "newrelic",
            "pino-sentry",
            "@opentelemetry/sdk-node",
            "@opentelemetry/api",
        ];
        let js_prefixes = [
            "@sentry/",
            "@bugsnag/",
            "@honeybadger-io/",
            "@airbrake/",
            "@appsignal/",
        ];
        let other = [
            ("requirements.txt", "sentry-sdk"),
            ("pyproject.toml", "sentry-sdk"),
            ("Pipfile", "sentry-sdk"),
            ("requirements.txt", "bugsnag"),
            ("requirements.txt", "rollbar"),
            ("requirements.txt", "honeybadger"),
            ("requirements.txt", "ddtrace"),
            ("pyproject.toml", "ddtrace"),
            ("requirements.txt", "opentelemetry-sdk"),
            ("pyproject.toml", "opentelemetry-sdk"),
            ("Gemfile", "sentry-ruby"),
            ("Gemfile", "sentry-rails"),
            ("Gemfile", "bugsnag"),
            ("Gemfile", "rollbar"),
            ("Gemfile", "honeybadger"),
            ("Gemfile", "airbrake"),
            ("Gemfile", "appsignal"),
            ("Cargo.toml", "sentry"),
            ("go.mod", "github.com/getsentry/sentry-go"),
            ("go.mod", "github.com/bugsnag/bugsnag-go"),
            ("go.mod", "github.com/rollbar/rollbar-go"),
            ("composer.json", "sentry/sentry-laravel"),
            ("composer.json", "sentry/sentry"),
            ("composer.json", "bugsnag/bugsnag-laravel"),
        ];
        if js.iter().any(|d| self.any_dep(d))
            || js_prefixes.iter().any(|p| self.dep_prefix(p))
            || other.iter().any(|(m, w)| self.other_dep(m, w))
        {
            return Some(State::Checked);
        }
        let candidates: Vec<&String> = self
            .files
            .iter()
            .filter(|f| BACKEND_CODE_EXTS.contains(&ext(f)) && !is_test_path(f) && !is_minified(f))
            .collect();
        let mut iter = candidates.into_iter();
        while let Some(f) = iter.next() {
            let Some(facts) = self.fact(f) else {
                if self.missing.borrow().contains(f.as_str()) {
                    self.prefetch_after(f, iter);
                    return None;
                }
                continue;
            };
            if facts.captures_errors {
                return Some(State::Checked);
            }
        }
        Some(State::Failing)
    }

    fn giant_files(&self) -> (Vec<(String, usize)>, Option<State>) {
        const SOURCE: &[&str] = &[
            "js", "jsx", "ts", "tsx", "mjs", "cjs", "py", "rb", "go", "rs", "java", "kt",
            "swift", "php", "c", "cc", "cpp", "h", "hpp", "cs", "ex", "exs", "dart", "scala",
            "m", "mm", "lua", "zig", "sql", "prisma", "graphql", "gql",
        ];
        let mut giant = Vec::new();
        let mut any = false;
        for f in &self.files {
            let lower = f.to_ascii_lowercase();
            if !SOURCE.contains(&ext(f))
                || lower.ends_with(".d.ts")
                || is_minified(f)
                || is_test_path(f)
                || lower.split('/').any(|s| {
                    matches!(
                        s,
                        "generated"
                            | "__generated__"
                            | "gen"
                            | "migrations"
                            | "migrate"
                            | "alembic"
                            | "fixtures"
                            | "__fixtures__"
                            | "__snapshots__"
                            | "snapshots"
                            | "third_party"
                            | "third-party"
                            | "assets"
                    )
                })
                || lower.contains(".gen.")
                || lower.contains(".generated.")
                || lower.contains("_pb.")
                || lower.contains(".pb.")
                || lower.contains("bundle")
            {
                continue;
            }
            any = true;
            let Some(facts) = self.fact(f) else { continue };
            if facts.generated {
                continue;
            }
            let lines = facts.giant_lines.unwrap_or(0);
            if lines > GIANT_LINES && facts.bytes / lines.max(1) < 200 {
                giant.push((f.clone(), lines));
            }
        }
        let state = if !giant.is_empty() {
            Some(State::Failing)
        } else if any {
            Some(State::Checked)
        } else {
            None
        };
        (giant, state)
    }

    fn secrets(&self) -> (Vec<SecretHit>, Option<State>, bool) {
        let tracked = self.src.tracked();
        let in_git = !matches!(tracked, Tracked::NotRepo);
        let mut complete = true;
        let files: Vec<String> = match tracked {
            Tracked::Files { files, complete: c } => {
                complete = c;
                files
                    .into_iter()
                    .filter(|f| !f.split('/').any(|s| s == "node_modules"))
                    .collect()
            }
            Tracked::Failed | Tracked::Unscanned => return (Vec::new(), None, false),
            Tracked::NotRepo => self.files.clone(),
        };
        let mut hits = Vec::new();
        let mut found = false;
        let mut reads = 0usize;
        let mut bytes = 0u64;
        let mut hit = |h: SecretHit, found: &mut bool| {
            *found = true;
            if hits.len() < 5 {
                hits.push(h);
            }
        };
        for f in &files {
            let n = name(f);
            let env = is_env_file(n);
            if env && !in_git {
                continue;
            }
            if is_lockfile(n) || is_binary_ext(ext(f)) {
                continue;
            }
            reads += 1;
            let left = MAX_SECRET_BYTES.saturating_sub(bytes);
            let read = if reads > MAX_SECRET_READS {
                SecretRead::OverBudget { read_bytes: 0 }
            } else {
                self.src.secret_read(f, left)
            };
            let read_bytes = match &read {
                SecretRead::Missing => 0,
                SecretRead::Skipped { read_bytes }
                | SecretRead::OverBudget { read_bytes }
                | SecretRead::Text { read_bytes, .. } => *read_bytes,
            };
            bytes += read_bytes;
            let facts = match read {
                SecretRead::Text { facts, .. } => facts,
                SecretRead::Skipped { .. } | SecretRead::Missing => continue,
                SecretRead::OverBudget { .. } => {
                    drop(hit);
                    return (hits, found.then_some(State::Failing), !in_git);
                }
            };
            if env {
                for l in facts.env_lines {
                    hit(
                        SecretHit {
                            file: f.clone(),
                            line: l,
                            kind: "secret in an environment file",
                        },
                        &mut found,
                    );
                }
            }
            for secret in facts.hits {
                hit(
                    SecretHit {
                        file: f.clone(),
                        line: secret.line,
                        kind: secret.kind,
                    },
                    &mut found,
                );
            }
        }
        drop(hit);
        let state = if found {
            Some(State::Failing)
        } else {
            complete.then_some(State::Checked)
        };
        (hits, state, !in_git)
    }
}

fn is_test_path(f: &str) -> bool {
    let lower = f.to_ascii_lowercase();
    let base = name(&lower);
    lower.split('/').any(|s| {
        matches!(
            s,
            "test"
                | "tests"
                | "__tests__"
                | "spec"
                | "e2e"
                | "fixtures"
                | "__fixtures__"
                | "__mocks__"
        )
    }) || lower.contains(".test.")
        || lower.contains(".spec.")
        || base.starts_with("test_")
        || base.ends_with("_test.py")
}

fn is_minified(f: &str) -> bool {
    let n = name(f);
    n.contains(".min.") || n.contains("-min.") || n.contains(".bundle.")
}

fn is_env_file(n: &str) -> bool {
    if n != ".env" && !n.starts_with(".env.") {
        return false;
    }
    let lower = n.to_ascii_lowercase();
    ![
        "example", "sample", "template", "dist", "defaults", "schema", "test", "ci",
    ]
    .iter()
    .any(|s| lower.ends_with(&format!(".{s}")) || lower.contains(&format!(".{s}.")))
}

fn is_lockfile(n: &str) -> bool {
    matches!(
        n,
        "package-lock.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "bun.lockb"
            | "bun.lock"
            | "Cargo.lock"
            | "Gemfile.lock"
            | "poetry.lock"
            | "composer.lock"
            | "go.sum"
            | "uv.lock"
            | "Pipfile.lock"
    )
}

fn is_binary_ext(e: &str) -> bool {
    matches!(
        e.to_ascii_lowercase().as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "avif"
            | "ico"
            | "woff"
            | "woff2"
            | "ttf"
            | "otf"
            | "eot"
            | "pdf"
            | "zip"
            | "gz"
            | "tgz"
            | "br"
            | "wasm"
            | "mp4"
            | "webm"
            | "mov"
            | "mp3"
            | "wav"
            | "jar"
            | "so"
            | "dylib"
            | "dll"
            | "exe"
            | "bin"
            | "psd"
            | "sketch"
            | "fig"
    )
}

const KEY_FORMATS: &[(&str, &str)] = &[
    (r"\bAKIA[0-9A-Z]{16}\b", "AWS access key"),
    (r"\b[sr]k_live_[0-9A-Za-z]{24,}", "Stripe live key"),
    (r"\bwhsec_[0-9A-Za-z+/=]{32,}", "Stripe webhook secret"),
    (r"\bgh[pousr]_[0-9A-Za-z]{36,}", "GitHub token"),
    (r"\bgithub_pat_[0-9A-Za-z_]{60,}", "GitHub token"),
    (r"\bxox[bpas]-[0-9]{8,}-[0-9A-Za-z-]{16,}", "Slack token"),
    (r"\bsk-ant-[0-9A-Za-z_-]{40,}", "Anthropic key"),
    (
        r"\bsk-(proj|svcacct|admin)-[0-9A-Za-z_-]{40,}",
        "OpenAI key",
    ),
    (
        r"\bsk-[0-9A-Za-z]{20}T3BlbkFJ[0-9A-Za-z]{20}\b",
        "OpenAI key",
    ),
    (r"\bAIza[0-9A-Za-z_-]{35}\b", "Google API key"),
    (
        r"-----BEGIN (RSA |EC |OPENSSH |DSA |ENCRYPTED )?PRIVATE KEY-----(?:\s|\\[nr])*[A-Za-z0-9+/=]{64}",
        "private key",
    ),
];

fn secrets_regex() -> &'static Regex {
    static ALL: OnceLock<Regex> = OnceLock::new();
    ALL.get_or_init(|| {
        let alt: Vec<String> = KEY_FORMATS
            .iter()
            .map(|(p, _)| format!("(?:{p})"))
            .collect();
        Regex::new(&alt.join("|")).expect("valid pattern")
    })
}

fn secret_kind(matched: &str) -> Option<&'static str> {
    static EACH: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let each = EACH.get_or_init(|| {
        KEY_FORMATS
            .iter()
            .map(|(p, k)| (Regex::new(p).expect("valid pattern"), *k))
            .collect()
    });
    each.iter()
        .find(|(r, _)| r.is_match(matched))
        .map(|(_, k)| *k)
}

fn text_of(buf: Vec<u8>) -> Option<String> {
    if buf.iter().take(8192).any(|b| *b == 0) {
        return None;
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn is_placeholder(key: &str) -> bool {
    if key.to_ascii_uppercase().contains("EXAMPLE") {
        return true;
    }
    let b = key.as_bytes();
    let (mut up, mut same) = (1, 1);
    for w in b.windows(2) {
        up = if w[0].is_ascii_alphanumeric() && w[1] == w[0] + 1 {
            up + 1
        } else {
            1
        };
        same = if w[1] == w[0] { same + 1 } else { 1 };
        if up >= 6 || same >= 6 {
            return true;
        }
    }
    false
}

fn secret_env_lines(text: &str) -> Vec<usize> {
    const PUBLIC: &[&str] = &[
        "PUBLIC_",
        "NEXT_PUBLIC_",
        "VITE_",
        "NUXT_PUBLIC_",
        "EXPO_PUBLIC_",
        "REACT_APP_",
        "GATSBY_",
    ];
    const SECRET: &[&str] = &[
        "KEY",
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "PWD",
        "CREDENTIAL",
        "PRIVATE",
    ];
    static URL_PASSWORD: OnceLock<Regex> = OnceLock::new();
    let url_password = re(&URL_PASSWORD, r"://[^/\s:@]+:[^@\s]+@");
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        let line = line.strip_prefix("export ").unwrap_or(line);
        if line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim().to_ascii_uppercase();
        let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
        if env_placeholder(value) || PUBLIC.iter().any(|p| name.starts_with(p)) {
            continue;
        }
        let password = url_password.is_match(value);
        let secret_name = name.split('_').any(|part| SECRET.contains(&part));
        if password || (secret_name && !value.contains("://")) {
            out.push(i + 1);
        }
    }
    out
}

fn env_placeholder(value: &str) -> bool {
    static REFERENCE: OnceLock<Regex> = OnceLock::new();
    let lower = value.to_ascii_lowercase();
    value.is_empty()
        || re(
            &REFERENCE,
            r"^\$(?:[A-Za-z_][A-Za-z0-9_]*|\{[A-Za-z_][A-Za-z0-9_]*\})$",
        )
        .is_match(value)
        || matches!(
            lower.as_str(),
            "changeme" | "change-me" | "example" | "placeholder" | "todo" | "dummy" | "test"
        )
        || lower.starts_with("your-")
        || lower.starts_with("your_")
        || (lower.len() >= 3 && lower.bytes().all(|b| b == b'x'))
        || (value.starts_with('<') && value.ends_with('>'))
}

fn evidence_text(file: &str, text: &str) -> String {
    static BLOCK: OnceLock<Regex> = OnceLock::new();
    let text = re(&BLOCK, r"(?s)<!--.*?-->|/\*.*?\*/").replace_all(text, " ");
    let slash = matches!(
        ext(file),
        "js" | "jsx" | "ts" | "tsx" | "mts" | "cts" | "mjs" | "cjs" | "go" | "rs" | "php"
    );
    let hash = matches!(
        ext(file),
        "yml" | "yaml" | "sh" | "py" | "rb" | "toml" | "php" | "ex" | "exs"
    ) || Project::is_container_file(file);
    text.lines()
        .filter(|line| {
            let l = line.trim_start();
            !(slash && l.starts_with("//") || hash && l.starts_with('#'))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn ci_known_non_test_commands(text: &str) -> bool {
    static SEPARATOR: OnceLock<Regex> = OnceLock::new();
    static KNOWN: OnceLock<Regex> = OnceLock::new();
    let known = re(
        &KNOWN,
        r"(?x)^(?:
            (?:npm|pnpm|yarn|bun)\s+(?:(?:-r|--filter\s+\S+)\s+)?(?:run\s+)?
                (?:ci|i|install|build|lint|format|fmt|typecheck|type-check|deploy|setup)(?:[ :\s]|$)
            |(?:make|just|cargo|go|gradle|gradlew|mvn|mvnw|dotnet|swift|mix)\s+
                (?:install|build|lint|format|fmt|typecheck|type-check|deploy|setup|check|restore|compile|package)(?:[ :\s]|$)
            |(?:(?:npx|pnpx|bunx)\s+)?(?:eslint|prettier|tsc|biome|ruff|black|rustfmt)\b
            |(?:pip3?|poetry|uv|bundle|composer)\s+(?:install|sync|check|update)\b
            |(?:echo|printf|cd|pwd|true|exit)\b
        )",
    );
    re(&SEPARATOR, r"&&|\|\||[;\n|]")
        .split(text)
        .map(|command| command.trim().trim_matches(['\'', '"']))
        .filter(|command| !command.is_empty())
        .all(|command| known.is_match(command))
}

fn ci_commands(text: &str) -> String {
    static STEP: OnceLock<Regex> = OnceLock::new();
    let step = re(
        &STEP,
        r"^(\s*)(?:-\s*)?(?:run|script|command|bash|powershell|pwsh):\s*(.*)$",
    );
    let mut out = String::new();
    let mut block = None;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(c) = step.captures(line) {
            let command = c[2].trim();
            block = matches!(command, "" | "|" | ">" | "|-" | ">-").then_some(c[1].len());
            if block.is_none() {
                match command.strip_prefix('[').and_then(|c| c.strip_suffix(']')) {
                    Some(list) => {
                        let (mut quote, mut entry) = (None, String::new());
                        for ch in list.chars().chain([',']) {
                            match (quote, ch) {
                                (None, '"' | '\'') if entry.trim().is_empty() => quote = Some(ch),
                                (Some(q), c) if c == q => quote = None,
                                (None, ',') => {
                                    out.push_str(entry.trim());
                                    out.push('\n');
                                    entry.clear();
                                }
                                _ => entry.push(ch),
                            }
                        }
                        if quote.is_some() {
                            out.push_str("unreadable-list-entry\n");
                        }
                    }
                    None => {
                        out.push_str(command);
                        out.push('\n');
                    }
                }
            }
        } else if let Some(indent) = block {
            if line.len() - line.trim_start().len() > indent {
                out.push_str(line.trim().trim_start_matches("- "));
                out.push('\n');
            } else {
                block = None;
            }
        }
    }
    out
}

fn readme_commands(text: &str) -> String {
    static INLINE: OnceLock<Regex> = OnceLock::new();
    static COMMAND: OnceLock<Regex> = OnceLock::new();
    let command = re(
        &COMMAND,
        r"^\s*(?:\$\s*)?(?:npx|npm|pnpm|yarn|bun|pip3?|poetry|uv|bundle|composer|mix|go|deno|make|bin/setup|bin/dev|cargo|python3?|flask|uvicorn|rails|docker|artisan)\b",
    );
    let project_command = |line: &str| {
        let words: Vec<_> = line
            .trim()
            .trim_start_matches('$')
            .split_whitespace()
            .collect();
        command.is_match(line)
            && !(words.first() == Some(&"npx")
                && words.get(1).is_some_and(|w| {
                    w.starts_with("create-") || w.contains("/create-") || *w == "degit"
                }))
    };
    let mut fence = None;
    let mut out = String::new();
    for line in text.lines() {
        let l = line.trim_start();
        let marker = if l.starts_with("```") {
            Some('`')
        } else if l.starts_with("~~~") {
            Some('~')
        } else {
            None
        };
        if let Some(m) = marker {
            if fence == Some(m) {
                fence = None;
            } else if fence.is_none() {
                fence = Some(m);
            }
            continue;
        }
        if fence.is_some() {
            if project_command(line) {
                out.push_str(line);
                out.push('\n');
            }
        } else if (line.starts_with("    ") || line.starts_with('\t')) && project_command(line) {
            out.push_str(line);
            out.push('\n');
        } else {
            for c in re(&INLINE, r"`([^`\n]+)`").captures_iter(line) {
                if project_command(&c[1]) {
                    out.push_str(&c[1]);
                    out.push('\n');
                }
            }
        }
    }
    out
}
