//! Backend anti-pattern rule registry and scope helpers, plus the extension
//! point rule packs register their own rows through ([`extend`]).
//!
//! [`ANTIPATTERNS`] holds the 30 v1 built-in backend rules across 6 scopes
//! (`security`, `resilience`, `data`, `api`, `observability`, `architecture`).

use std::sync::{OnceLock, RwLock};

/// One `ANTIPATTERNS` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Antipattern {
    pub id: &'static str,
    pub category: &'static str,
    /// Rule scopes (e.g. `["security"]`).
    pub scopes: Option<&'static [&'static str]>,
    /// `Some("error")`, `Some("advisory")`, or `None` (`finding()` defaults to `"warning"`).
    pub severity: Option<&'static str>,
    pub name: &'static str,
    pub description: &'static str,
    /// Playbook section in `craft-floor.md` or command reference.
    pub skill_section: Option<&'static str>,
    /// Playbook guideline anchor.
    pub skill_guideline: Option<&'static str>,
}

/// Built-in v1 backend anti-pattern rules, in registry order.
pub static ANTIPATTERNS: &[Antipattern] = &[
    // ── security (7) ──────────────────────────────────────────────────────────
    Antipattern {
        id: "raw-sql-interpolation",
        category: "security",
        scopes: Some(&["security"]),
        severity: Some("error"),
        name: "Raw SQL string interpolation",
        description: "SQL query built via string interpolation, f-string, or concatenation. Use bound parameters or a parameterized query builder instead.",
        skill_section: Some("Data & Queries"),
        skill_guideline: Some("Parameterize every SQL/NoSQL query"),
    },
    Antipattern {
        id: "hardcoded-secret",
        category: "security",
        scopes: Some(&["security"]),
        severity: Some("error"),
        name: "Hardcoded secret or credential",
        description: "Credential, private key, or token literal embedded in source, config, or container definition. Load secrets from a runtime secret manager or environment variable.",
        skill_section: Some("Security"),
        skill_guideline: Some("Never embed credentials or tokens in source"),
    },
    Antipattern {
        id: "jwt-unverified-decode",
        category: "security",
        scopes: Some(&["security"]),
        severity: Some("error"),
        name: "JWT decoded without signature verification",
        description: "JWT parsed with decode() or signature verification disabled (`verify_signature: False`, `algorithms: [\"none\"]`). Always verify signatures, issuer, audience, and expiration.",
        skill_section: Some("Security"),
        skill_guideline: Some("Verify JWT signatures and claims"),
    },
    Antipattern {
        id: "tls-verify-disabled",
        category: "security",
        scopes: Some(&["security"]),
        severity: Some("error"),
        name: "TLS certificate verification disabled",
        description: "TLS certificate validation disabled (`rejectUnauthorized: false`, `verify=False`, `NODE_TLS_REJECT_UNAUTHORIZED=0`, `curl -k`). Keep strict certificate verification enabled.",
        skill_section: Some("Security"),
        skill_guideline: Some("Enforce TLS verification"),
    },
    Antipattern {
        id: "permissive-cors-credentials",
        category: "security",
        scopes: Some(&["security"]),
        severity: Some("error"),
        name: "Permissive CORS origin with credentials",
        description: "CORS configuration allows wildcard or unconditionally reflected origins alongside `credentials: true`. Restrict allowed origins to an explicit allowlist.",
        skill_section: Some("Security"),
        skill_guideline: Some("Never combine wildcard CORS with credentials"),
    },
    Antipattern {
        id: "missing-rate-limit-public",
        category: "security",
        scopes: Some(&["security"]),
        severity: None,
        name: "Public or auth route missing rate limit",
        description: "Authentication, registration, password-reset, or public token endpoint lacks rate-limiting middleware or throttling policy.",
        skill_section: Some("Security"),
        skill_guideline: Some("Rate limit public and auth endpoints"),
    },
    Antipattern {
        id: "mass-assignment-unguarded",
        category: "security",
        scopes: Some(&["security"]),
        severity: None,
        name: "Unguarded mass assignment from request body",
        description: "Raw request body passed directly into an ORM create/update call or entity assignment without an explicit field allowlist or validated schema.",
        skill_section: Some("Boundaries & Contracts"),
        skill_guideline: Some("Validate all external payloads at the edge"),
    },

    // ── resilience (6) ────────────────────────────────────────────────────────
    Antipattern {
        id: "swallowed-error",
        category: "resilience",
        scopes: Some(&["resilience"]),
        severity: None,
        name: "Swallowed exception or rejected promise",
        description: "Empty catch/except block or no-op `.catch(() => {})` silently discards failures. Log with context, wrap and rethrow, or explicitly handle the fallback.",
        skill_section: Some("Resilience"),
        skill_guideline: Some("Never swallow errors silently"),
    },
    Antipattern {
        id: "missing-outbound-timeout",
        category: "resilience",
        scopes: Some(&["resilience"]),
        severity: None,
        name: "Outbound network call without timeout",
        description: "HTTP/RPC request omits an explicit `timeout` or `AbortSignal`. Unbounded outbound calls can exhaust worker pools and connection limits.",
        skill_section: Some("Resilience"),
        skill_guideline: Some("Bound every outbound call with a timeout"),
    },
    Antipattern {
        id: "unbounded-retry-loop",
        category: "resilience",
        scopes: Some(&["resilience"]),
        severity: None,
        name: "Unbounded retry loop",
        description: "Infinite loop or unbounded recursive retry around a failing operation without a max-attempt cap and backoff. Bound retry budgets with jittered exponential backoff.",
        skill_section: Some("Resilience"),
        skill_guideline: Some("Bound retry attempts with backoff"),
    },
    Antipattern {
        id: "blocking-io-in-async",
        category: "resilience",
        scopes: Some(&["resilience"]),
        severity: None,
        name: "Blocking I/O inside async execution path",
        description: "Synchronous filesystem, crypto, sleep, or subprocess call inside an `async` handler stalls the event loop. Use non-blocking async APIs or offload to a worker.",
        skill_section: Some("Resilience"),
        skill_guideline: Some("Avoid blocking calls in async handlers"),
    },
    Antipattern {
        id: "missing-graceful-shutdown",
        category: "resilience",
        scopes: Some(&["resilience"]),
        severity: None,
        name: "Server entrypoint missing graceful shutdown",
        description: "Server bootstrap binds a listener without handling `SIGTERM`/`SIGINT` or lifecycle shutdown hooks to drain in-flight requests and close pools.",
        skill_section: Some("Resilience"),
        skill_guideline: Some("Handle SIGTERM/SIGINT graceful drain"),
    },
    Antipattern {
        id: "non-idempotent-webhook-handler",
        category: "resilience",
        scopes: Some(&["resilience"]),
        severity: None,
        name: "Non-idempotent webhook handler",
        description: "Webhook receiver mutates state or triggers side effects without checking a delivery/event idempotency key or unique deduplication record.",
        skill_section: Some("Resilience"),
        skill_guideline: Some("Deduplicate webhook deliveries"),
    },

    // ── data (6) ──────────────────────────────────────────────────────────────
    Antipattern {
        id: "unsafe-destructive-migration",
        category: "data",
        scopes: Some(&["data"]),
        severity: Some("error"),
        name: "Unsafe or destructive database migration",
        description: "Migration drops tables/columns, truncates data, alters column types destructively, adds `NOT NULL` without a default, or builds an index without `CONCURRENTLY`.",
        skill_section: Some("Migrations"),
        skill_guideline: Some("Prefer expand/contract zero-downtime migrations"),
    },
    Antipattern {
        id: "float-monetary-column",
        category: "data",
        scopes: Some(&["data"]),
        severity: None,
        name: "Floating-point monetary column",
        description: "Monetary field (`price`, `amount`, `balance`, `fee`, `total`, etc.) uses binary `FLOAT`/`DOUBLE`/`REAL`. Store minor currency units as integer or fixed-point `DECIMAL`/`NUMERIC`.",
        skill_section: Some("Data & Queries"),
        skill_guideline: Some("Store money as integer minor units or NUMERIC/DECIMAL"),
    },
    Antipattern {
        id: "query-in-loop",
        category: "data",
        scopes: Some(&["data"]),
        severity: None,
        name: "Database query inside loop (N+1)",
        description: "ORM or SQL query executed inside a `for`/`while`/`.map`/`.forEach` loop. Batch with `IN`/joins or DataLoader to eliminate N+1 round trips.",
        skill_section: Some("Data & Queries"),
        skill_guideline: Some("Batch or join related lookups"),
    },
    Antipattern {
        id: "unbounded-select",
        category: "data",
        scopes: Some(&["data"]),
        severity: None,
        name: "Unbounded SELECT or collection query",
        description: "Non-aggregate `SELECT` or ORM `findMany`/`all` query has no `LIMIT`/`take` bound. Add an explicit upper bound or cursor pagination.",
        skill_section: Some("Data & Queries"),
        skill_guideline: Some("Bound all list queries with explicit limits"),
    },
    Antipattern {
        id: "unindexed-foreign-key",
        category: "data",
        scopes: Some(&["data"]),
        severity: None,
        name: "Unindexed foreign key column",
        description: "Foreign key constraint or Prisma `@relation` has no covering index on its leading column(s), causing slow joins and table locks on parent deletes.",
        skill_section: Some("Data & Queries"),
        skill_guideline: Some("Index foreign key columns"),
    },
    Antipattern {
        id: "transaction-external-io",
        category: "data",
        scopes: Some(&["data"]),
        severity: None,
        name: "External I/O inside database transaction",
        description: "Network request, email dispatch, or queue publish performed inside an open DB transaction holds locks across slow I/O. Move side effects to after commit or a transactional outbox.",
        skill_section: Some("Resilience"),
        skill_guideline: Some("Keep external I/O outside database transactions"),
    },

    // ── api (4) ───────────────────────────────────────────────────────────────
    Antipattern {
        id: "exposed-stack-trace",
        category: "api",
        scopes: Some(&["api"]),
        severity: Some("error"),
        name: "Exposed stack trace or debug mode",
        description: "HTTP error response returns raw stack traces (`err.stack`, `traceback.format_exc()`) or enables `debug=True` in server config. Return safe structured errors and log details internally.",
        skill_section: Some("Boundaries & Contracts"),
        skill_guideline: Some("Never leak stack traces in API responses"),
    },
    Antipattern {
        id: "unpaginated-collection-endpoint",
        category: "api",
        scopes: Some(&["api"]),
        severity: None,
        name: "Unpaginated collection endpoint",
        description: "Collection `GET` route, OpenAPI list operation, or GraphQL list query accepts no pagination parameters (`cursor`, `after`, `limit`, `page`).",
        skill_section: Some("Boundaries & Contracts"),
        skill_guideline: Some("Paginate collection endpoints"),
    },
    Antipattern {
        id: "inconsistent-error-envelope",
        category: "api",
        scopes: Some(&["api"]),
        severity: None,
        name: "Inconsistent HTTP error response envelope",
        description: "Handlers in the same module mix incompatible error payload shapes or diverge from the project's declared `api.errorEnvelope` convention.",
        skill_section: Some("Boundaries & Contracts"),
        skill_guideline: Some("Return consistent error envelopes"),
    },
    Antipattern {
        id: "orm-entity-direct-return",
        category: "api",
        scopes: Some(&["api"]),
        severity: None,
        name: "Raw ORM entity returned directly over API",
        description: "Route handler returns an unselected ORM model directly in the HTTP response, risking accidental leakage of internal or sensitive columns. Map through an explicit projection or DTO.",
        skill_section: Some("Boundaries & Contracts"),
        skill_guideline: Some("Return explicit DTOs, never raw ORM entities"),
    },

    // ── observability (3) ─────────────────────────────────────────────────────
    Antipattern {
        id: "unstructured-console-log",
        category: "observability",
        scopes: Some(&["observability"]),
        severity: Some("advisory"),
        name: "Unstructured console.log or print in backend code",
        description: "Plain `console.log`/`print` call emits unstructured text without log levels or correlation context. Prefer the project's structured logger.",
        skill_section: Some("Observability"),
        skill_guideline: Some("Use structured logging instead of console.log/print"),
    },
    Antipattern {
        id: "logged-sensitive-field",
        category: "observability",
        scopes: Some(&["observability"]),
        severity: None,
        name: "Sensitive field passed to logger",
        description: "Logger or console statement references a sensitive field (`password`, `token`, `secret`, `apiKey`, `authorization`, `cookie`, `ssn`, `creditCard`). Redact or omit secrets before logging.",
        skill_section: Some("Observability"),
        skill_guideline: Some("Redact credentials and PII from logs"),
    },
    Antipattern {
        id: "missing-health-probe",
        category: "observability",
        scopes: Some(&["observability"]),
        severity: Some("advisory"),
        name: "Service missing health or readiness probe",
        description: "Service entrypoint, OpenAPI contract, or Dockerfile exposes traffic without defining a `/health` / `/ready` / `/live` probe or `HEALTHCHECK`.",
        skill_section: Some("Observability"),
        skill_guideline: Some("Expose liveness and readiness probes"),
    },

    // ── architecture (4) ──────────────────────────────────────────────────────
    Antipattern {
        id: "layer-boundary-violation",
        category: "architecture",
        scopes: Some(&["architecture"]),
        severity: None,
        name: "Layer boundary dependency violation",
        description: "Inner architectural layer imports from an outer layer in `ARCHITECTURE.md` `layers.order`. Keep dependencies pointing inward toward domain logic.",
        skill_section: Some("Architecture"),
        skill_guideline: Some("Respect declared layer dependency direction"),
    },
    Antipattern {
        id: "god-service-file",
        category: "architecture",
        scopes: Some(&["architecture"]),
        severity: Some("advisory"),
        name: "Oversized god service or controller file",
        description: "Backend module exceeds size/fan-out limits (> 400 code lines, > 12 exported functions/handlers, or > 15 imports). Split by bounded capability or layer.",
        skill_section: Some("Architecture"),
        skill_guideline: Some("Keep modules cohesive and bounded"),
    },
    Antipattern {
        id: "circular-module-import",
        category: "architecture",
        scopes: Some(&["architecture"]),
        severity: None,
        name: "Circular module import",
        description: "Local modules form a dependency cycle, coupling lifecycles and initialization order. Extract shared contracts or invert the dependency.",
        skill_section: Some("Architecture"),
        skill_guideline: Some("Break circular module dependencies"),
    },
    Antipattern {
        id: "architecture-token-drift",
        category: "architecture",
        scopes: Some(&["architecture"]),
        severity: None,
        name: "Code drifts from ARCHITECTURE.md conventions",
        description: "Implementation contradicts normative `ARCHITECTURE.md` frontmatter conventions (pagination style, ID format, error envelope, logging backend, or timeout budget).",
        skill_section: Some("Architecture"),
        skill_guideline: Some("Honor ARCHITECTURE.md normative conventions"),
    },
];

/// High-signal rules evaluated on every `PostToolUse` edit hook.
/// Deeper cross-file, query, API, and observability rules wait for `Stop`
/// or manual `platypus detect`.
pub const IMMEDIATE_TIER_RULES: &[&str] = &[
    "raw-sql-interpolation",
    "hardcoded-secret",
    "jwt-unverified-decode",
    "tls-verify-disabled",
    "swallowed-error",
    "missing-outbound-timeout",
    "unbounded-retry-loop",
    "unsafe-destructive-migration",
    "float-monetary-column",
    "exposed-stack-trace",
    "layer-boundary-violation",
];

/// Analysis engines and rule kinds supported by the detector.
pub static RULE_ENGINE_SUPPORT: &[(&str, &[&str])] = &[
    ("ast", &["typescript", "javascript", "python", "sql"]),
    ("lexical", &["prisma", "openapi", "graphql", "dockerfile", "env"]),
    ("cross-file", &["import-graph", "project-health"]),
];

// ─── Rule-pack extension ─────────────────────────────────────────────────────

static EXTRA_ANTIPATTERNS: OnceLock<RwLock<Vec<&'static [Antipattern]>>> = OnceLock::new();

fn extra_rows() -> &'static RwLock<Vec<&'static [Antipattern]>> {
    EXTRA_ANTIPATTERNS.get_or_init(|| RwLock::new(Vec::new()))
}

fn extra_slices() -> Vec<&'static [Antipattern]> {
    match extra_rows().read() {
        Ok(guard) => guard.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    }
}

/// Register a downstream rule pack's rows so [`all_antipatterns`],
/// [`get_antipattern`], [`get_ap`], [`advisory_rule_ids`],
/// [`get_rules_for_category`], and [`rule_scopes`] include them alongside
/// [`ANTIPATTERNS`].
///
/// Idempotent for the same static slice.
///
/// # Panics
/// When a row's id collides with a built-in id or with a row another pack
/// already registered.
pub fn extend(rows: &'static [Antipattern]) {
    let mut registered = match extra_rows().write() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if registered.iter().any(|slice| std::ptr::eq(*slice, rows)) {
        return;
    }
    let mut rejected: Option<String> = None;
    for row in rows {
        if let Some(existing) = ANTIPATTERNS.iter().find(|built_in| built_in.id == row.id) {
            rejected = Some(format!(
                "registry::extend: rule id {:?} collides with the built-in rule {:?}; \
                 namespace pack ids (e.g. \"mypack/{}\")",
                row.id, existing.name, row.id
            ));
            break;
        }
        if registered
            .iter()
            .any(|slice| slice.iter().any(|other| other.id == row.id))
        {
            rejected = Some(format!(
                "registry::extend: rule id {:?} is already registered by another rule pack",
                row.id
            ));
            break;
        }
    }
    if let Some(message) = rejected {
        drop(registered);
        panic!("{message}");
    }
    registered.push(rows);
}

/// Every rule the process knows: the built-ins in registry order, then each
/// pack's rows in registration order.
pub fn all_antipatterns() -> impl Iterator<Item = &'static Antipattern> {
    ANTIPATTERNS
        .iter()
        .chain(extra_slices().into_iter().flat_map(|slice| slice.iter()))
}

/// Look up a rule by id, including any registered rule packs.
pub fn get_antipattern(id: &str) -> Option<&'static Antipattern> {
    all_antipatterns().find(|rule| rule.id == id)
}

/// Alias of [`get_antipattern`].
pub fn get_ap(id: &str) -> Option<&'static Antipattern> {
    get_antipattern(id)
}

/// Ids of rules whose registry severity is `"advisory"`, in registry order.
pub fn advisory_rule_ids() -> impl Iterator<Item = &'static str> {
    all_antipatterns()
        .filter(|rule| rule.severity == Some("advisory"))
        .map(|rule| rule.id)
}

/// True when `id` is registered with `"advisory"` severity.
pub fn is_advisory_rule(id: &str) -> bool {
    advisory_rule_ids().any(|r| r == id)
}

/// All rules belonging to `category`.
pub fn get_rules_for_category(category: &str) -> Vec<&'static Antipattern> {
    all_antipatterns()
        .filter(|rule| rule.category == category)
        .collect()
}

/// Engine targets supported for `engine` (empty for an unknown engine).
pub fn get_rule_engine_support(engine: &str) -> &'static [&'static str] {
    RULE_ENGINE_SUPPORT
        .iter()
        .find(|(e, _)| *e == engine)
        .map(|(_, s)| *s)
        .unwrap_or(&[])
}

/// Every scope tag declared by any rule, first-seen order.
pub fn rule_scopes() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for rule in all_antipatterns() {
        for scope in rule.scopes.unwrap_or(&[]) {
            if !out.contains(scope) {
                out.push(scope);
            }
        }
    }
    out
}

/// Keep findings whose rule declares at least one requested scope; empty keeps all.
pub fn filter_by_scopes<F, G>(findings: Vec<F>, scopes: &[&str], antipattern_of: G) -> Vec<F>
where
    G: Fn(&F) -> &str,
{
    if scopes.is_empty() {
        return findings;
    }
    findings
        .into_iter()
        .filter(|f| {
            get_antipattern(antipattern_of(f))
                .and_then(|rule| rule.scopes)
                .unwrap_or(&[])
                .iter()
                .any(|scope| scopes.contains(scope))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_shape() {
        assert_eq!(ANTIPATTERNS.len(), 30);
        assert_eq!(IMMEDIATE_TIER_RULES.len(), 11);
        assert_eq!(ANTIPATTERNS[0].id, "raw-sql-interpolation");
        assert_eq!(
            rule_scopes(),
            vec![
                "security",
                "resilience",
                "data",
                "api",
                "observability",
                "architecture"
            ]
        );
        assert_eq!(
            get_antipattern("raw-sql-interpolation").unwrap().severity,
            Some("error")
        );
        assert!(is_advisory_rule("unstructured-console-log"));
        assert!(is_advisory_rule("god-service-file"));
        assert!(is_advisory_rule("missing-health-probe"));
        assert!(!is_advisory_rule("architecture-token-drift"));
        assert_eq!(
            get_antipattern("architecture-token-drift").unwrap().severity,
            None
        );
        for id in IMMEDIATE_TIER_RULES {
            assert!(get_antipattern(id).is_some(), "missing immediate rule {id}");
        }
        assert_eq!(
            get_rule_engine_support("ast"),
            &["typescript", "javascript", "python", "sql"]
        );
        assert!(get_rule_engine_support("nope").is_empty());
        let ids: std::collections::HashSet<&str> = ANTIPATTERNS.iter().map(|r| r.id).collect();
        assert_eq!(ids.len(), ANTIPATTERNS.len());
    }

    static PACK_ROWS: &[Antipattern] = &[
        Antipattern {
            id: "testpack/one",
            category: "quality",
            scopes: None,
            severity: Some("warning"),
            name: "Test pack rule one",
            description: "First row of the registry-extension test pack.",
            skill_section: None,
            skill_guideline: None,
        },
        Antipattern {
            id: "testpack/two",
            category: "testpack-only",
            scopes: None,
            severity: Some("error"),
            name: "Test pack rule two",
            description: "Second row of the registry-extension test pack.",
            skill_section: None,
            skill_guideline: None,
        },
    ];

    static COLLIDING_ROWS: &[Antipattern] = &[Antipattern {
        id: "raw-sql-interpolation",
        category: "security",
        scopes: None,
        severity: None,
        name: "Collides with a built-in",
        description: "Registering this must panic.",
        skill_section: None,
        skill_guideline: None,
    }];

    #[test]
    fn extension_is_visible_to_every_lookup() {
        assert!(get_antipattern("testpack/one").is_none());
        extend(PACK_ROWS);
        extend(PACK_ROWS);

        let one = get_antipattern("testpack/one").expect("pack row resolves");
        assert_eq!(one.name, "Test pack rule one");
        assert_eq!(
            get_ap("testpack/two").map(|r| r.severity),
            Some(Some("error"))
        );

        let all: Vec<&str> = all_antipatterns().map(|r| r.id).collect();
        assert_eq!(all.len(), ANTIPATTERNS.len() + PACK_ROWS.len());
        assert_eq!(all[0], "raw-sql-interpolation");
        assert_eq!(
            &all[ANTIPATTERNS.len()..],
            &["testpack/one", "testpack/two"]
        );

        let quality: Vec<&str> = get_rules_for_category("quality")
            .iter()
            .map(|r| r.id)
            .collect();
        assert!(quality.contains(&"testpack/one"));
        assert!(!is_advisory_rule("testpack/one"));

        let f = crate::findings::finding("testpack/two", "a.ts", "snip", 3.0);
        assert_eq!(f.name, "Test pack rule two");
        assert_eq!(f.severity, "error");
        assert_eq!(f.category.as_deref(), Some("testpack-only"));
    }

    #[test]
    fn built_in_id_collision_panics() {
        let err = std::panic::catch_unwind(|| extend(COLLIDING_ROWS)).unwrap_err();
        let message = err
            .downcast_ref::<String>()
            .map(String::as_str)
            .unwrap_or("");
        assert!(
            message.contains("collides with the built-in rule"),
            "{message}"
        );
        assert!(message.contains("raw-sql-interpolation"), "{message}");
    }
}
