//! Backend static analysis check dispatchers across the 6 scopes:
//! `security`, `resilience`, `data`, `api`, `observability`, `architecture`.

pub mod api;
pub mod architecture;
pub mod contracts;
pub mod data;
pub mod observability;
pub mod resilience;
pub mod security;

use platypus_foundation::architecture::ArchitecturePolicy;
use platypus_foundation::findings::Finding;

use crate::ast::parse_tree;
use crate::lang::{classify_file, FileKind};

pub use architecture::check_circular_imports;
pub use observability::check_project_health_probe;

/// Run all applicable built-in backend checks for a single file.
pub fn analyze_file(
    content: &str,
    file_path: &str,
    arch: Option<&ArchitecturePolicy>,
) -> Vec<Finding> {
    let kind = classify_file(file_path);
    if kind == FileKind::Unknown {
        return Vec::new();
    }
    let tree = parse_tree(kind, content);
    let mut findings = Vec::new();
    findings.extend(security::check(kind, content, file_path, tree.as_ref()));
    findings.extend(resilience::check(kind, content, file_path, tree.as_ref()));
    findings.extend(data::check(kind, content, file_path, tree.as_ref()));
    findings.extend(api::check(kind, content, file_path, tree.as_ref(), arch));
    findings.extend(observability::check(kind, content, file_path, tree.as_ref()));
    findings.extend(architecture::check(
        kind,
        content,
        file_path,
        tree.as_ref(),
        arch,
    ));
    findings
}

/// Built-in rule IDs that can potentially fire on `file_path` under `arch`.
/// Used by `platypus detect --report-unused-ignores` so waivers for rules
/// that cannot run on a given ecosystem are not falsely flagged as stale.
pub fn rules_for_file(file_path: &str, arch: Option<&ArchitecturePolicy>) -> Vec<&'static str> {
    rules_for_kind(classify_file(file_path), arch)
}

/// Built-in rule IDs that can potentially fire for a given [`FileKind`] under `arch`.
pub fn rules_for_kind(kind: FileKind, arch: Option<&ArchitecturePolicy>) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = match kind {
        FileKind::TypeScript | FileKind::JavaScript | FileKind::Python => vec![
            "raw-sql-interpolation",
            "hardcoded-secret",
            "jwt-unverified-decode",
            "tls-verify-disabled",
            "permissive-cors-credentials",
            "missing-rate-limit-public",
            "mass-assignment-unguarded",
            "swallowed-error",
            "missing-outbound-timeout",
            "unbounded-retry-loop",
            "blocking-io-in-async",
            "missing-graceful-shutdown",
            "non-idempotent-webhook-handler",
            "unsafe-destructive-migration",
            "float-monetary-column",
            "query-in-loop",
            "unbounded-select",
            "transaction-external-io",
            "exposed-stack-trace",
            "unpaginated-collection-endpoint",
            "inconsistent-error-envelope",
            "orm-entity-direct-return",
            "unstructured-console-log",
            "logged-sensitive-field",
            "missing-health-probe",
            "god-service-file",
            "circular-module-import",
        ],
        FileKind::Sql => vec![
            "unsafe-destructive-migration",
            "float-monetary-column",
            "unbounded-select",
            "unindexed-foreign-key",
        ],
        FileKind::Prisma => vec!["float-monetary-column", "unindexed-foreign-key"],
        FileKind::OpenApi => vec![
            "hardcoded-secret",
            "missing-rate-limit-public",
            "unpaginated-collection-endpoint",
            "missing-health-probe",
        ],
        FileKind::GraphQl => vec!["unpaginated-collection-endpoint"],
        FileKind::Dockerfile => vec![
            "hardcoded-secret",
            "tls-verify-disabled",
            "missing-health-probe",
        ],
        FileKind::EnvFile => vec!["hardcoded-secret", "tls-verify-disabled"],
        FileKind::Unknown => Vec::new(),
    };

    if let Some(p) = arch {
        if p.has_layers() && kind.is_code() {
            ids.push("layer-boundary-violation");
        }
        if p.has_conventions()
            && matches!(
                kind,
                FileKind::TypeScript
                    | FileKind::JavaScript
                    | FileKind::Python
                    | FileKind::Sql
                    | FileKind::Prisma
            )
        {
            ids.push("architecture-token-drift");
        }
    }
    ids
}
