//! System & Architecture schema constants and stamp helpers (`SYSTEM.md` +
//! `.platypus/architecture.json`).

use once_cell::sync::Lazy;
use regex::Regex;

pub const SYSTEM_SCHEMA_VERSION: i64 = 1;
pub const ARCHITECTURE_SIDECAR_SCHEMA_VERSION: i64 = 1;

pub const SYSTEM_CANONICAL_SECTIONS: [&str; 6] = [
    "Topology",
    "Stack",
    "Consumers & Actors",
    "System Purpose & Domain Invariants",
    "SLOs & Scale Envelope",
    "Compliance & Data Classification",
];

pub const VALID_TOPOLOGIES: [&str; 5] = [
    "monolith",
    "modular-monolith",
    "microservices",
    "event-driven",
    "serverless",
];

pub const VALID_API_STYLES: [&str; 4] = ["rest", "graphql", "grpc", "hybrid"];
pub const VALID_API_VERSIONING: [&str; 3] = ["url-prefix", "header", "none"];
pub const VALID_API_PAGINATION: [&str; 3] = ["cursor", "offset", "keyset"];
pub const VALID_API_ERROR_ENVELOPES: [&str; 3] = ["rfc9457", "custom", "graphql-errors"];
pub const VALID_DATA_ID_FORMATS: [&str; 4] = ["uuidv7", "ulid", "uuid", "bigint"];
pub const VALID_DATA_MIGRATIONS: [&str; 6] = ["prisma", "drizzle", "alembic", "golang-migrate", "flyway", "sql"];

static SYSTEM_STAMP_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?im)^[ \t]*<!--[ \t]*platypus:system-schema[ \t]+(\d+)[ \t]*-->[ \t]*$").unwrap());

pub fn system_stamp_line(version: i64) -> String {
    format!("<!-- platypus:system-schema {} -->", version)
}

/// Read `<!-- platypus:system-schema N -->` from `SYSTEM.md`.
pub fn read_system_schema_version(markdown: &str) -> Option<i64> {
    let m = SYSTEM_STAMP_RE.captures(markdown)?;
    m[1].parse::<i64>().ok()
}

/// Insert or replace `<!-- platypus:system-schema N -->` in `SYSTEM.md`.
pub fn stamp_system_schema(markdown: &str, version: i64) -> String {
    let line = system_stamp_line(version);
    if SYSTEM_STAMP_RE.is_match(markdown) {
        return SYSTEM_STAMP_RE.replacen(markdown, 1, line.as_str()).into_owned();
    }
    let mut lines: Vec<String> = markdown.split('\n').map(|s| s.to_string()).collect();
    let heading = lines.iter().position(|l| is_h1(l));
    match heading {
        None => format!("{}\n\n{}", line, markdown.trim_start_matches('\n')),
        Some(i) => {
            lines.insert(i + 1, String::new());
            lines.insert(i + 2, line);
            lines.join("\n")
        }
    }
}

fn is_h1(l: &str) -> bool {
    let Some(rest) = l.strip_prefix('#') else { return false };
    let trimmed = rest.trim_start_matches(|c: char| c.is_whitespace());
    trimmed.len() < rest.len() && !trimmed.is_empty()
}

/// Read `schemaVersion` from `.platypus/architecture.json`.
pub fn read_sidecar_schema_version(sidecar: Option<&serde_json::Value>) -> Option<i64> {
    let v = sidecar?.as_object()?.get("schemaVersion")?;
    if let Some(i) = v.as_i64() {
        return Some(i);
    }
    if let Some(f) = v.as_f64() {
        if f.fract() == 0.0 && f.is_finite() {
            return Some(f as i64);
        }
    }
    None
}
