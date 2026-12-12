//! Per-file glue for `platypus detect --report-unused-ignores`.

use platypus_core::architecture::ArchitecturePolicy;
use platypus_core::checks::rules_for_kind;
use platypus_core::findings::Finding;
use platypus_core::inline_ignores::{apply_inline_ignores_reporting_unused, UnusedDirective};
use platypus_core::lang::{classify_file, FileKind};
use platypus_core::registry::{get_antipattern, ANTIPATTERNS};

/// Finding id for a waiver that matched nothing.
pub const UNUSED_IGNORE_ID: &str = "unused-ignore";

pub const UNUSED_IGNORE_NAME: &str = "Unused inline ignore";

/// `--report-unused-ignores` with `--no-inline-ignores` or `--no-config`.
pub const NEEDS_INLINE_IGNORES: &str =
    "Error: --report-unused-ignores needs inline ignores enabled\n";

/// `platypus-<variant> <rule>`, the snippet a finding carries.
pub fn directive_snippet(variant: &str, rule: &str) -> String {
    format!("platypus-{variant} {rule}")
}

fn description(variant: &str, rule: &str) -> String {
    let keyword = format!("platypus-{variant}");
    let scope = match variant {
        "disable" => "in this file",
        "disable-line" => "on this line",
        "disable-next-line" => "on the next line",
        _ => "here",
    };
    if rule == "*" {
        format!(
            "This {keyword} waiver covers every rule but waived no finding {scope}. Delete it, or the next real finding {scope} is swallowed."
        )
    } else {
        format!(
            "This {keyword} waiver names {rule} but waived no finding {scope}. Delete it, or the next real {rule} finding {scope} is swallowed."
        )
    }
}

fn finding_for(file: &str, unused: &UnusedDirective) -> Finding {
    Finding {
        antipattern: UNUSED_IGNORE_ID.to_string(),
        name: UNUSED_IGNORE_NAME.to_string(),
        description: description(&unused.variant, &unused.rule),
        severity: "warning".to_string(),
        category: None,
        file: file.to_string(),
        line: unused.source_line as f64,
        snippet: directive_snippet(&unused.variant, &unused.rule),
        advisory: None,
        extras: Default::default(),
    }
}

/// Which engine/file mode scanned a file, as far as judging its waivers needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanEngine {
    Backend { kind: FileKind },
}

impl ScanEngine {
    pub fn for_file(file_path: &str) -> Self {
        ScanEngine::Backend {
            kind: classify_file(file_path),
        }
    }
}

/// Whether a waiver naming `rule` can be judged on this run.
pub fn rule_can_fire(
    rule: &str,
    engine: ScanEngine,
    architecture: Option<&ArchitecturePolicy>,
) -> bool {
    if rule == "*" {
        return true;
    }
    if get_antipattern(rule).is_none() {
        return false;
    }
    let ScanEngine::Backend { kind } = engine;
    !is_built_in(rule) || rules_for_kind(kind, architecture).contains(&rule)
}

fn is_built_in(rule: &str) -> bool {
    ANTIPATTERNS.iter().any(|ap| ap.id == rule)
}

/// Drop what the file's waivers would drop, then append an `unused-ignore`
/// finding for each rule that waived nothing and could have fired on this run.
pub fn merge_unused_ignores(
    file: &str,
    findings: Vec<Finding>,
    content: &str,
    engine: ScanEngine,
    architecture: Option<&ArchitecturePolicy>,
) -> Vec<Finding> {
    let (mut findings, unused) = apply_inline_ignores_reporting_unused(findings, Some(content));
    findings.extend(
        unused
            .into_iter()
            .filter(|unused| rule_can_fire(&unused.rule, engine, architecture))
            .map(|unused| finding_for(file, &unused)),
    );
    findings
}

/// Split `unused-ignore` findings out so a later `--scope` or `ignoreRules`
/// pass cannot drop them.
pub fn partition_unused_ignores(findings: Vec<Finding>) -> (Vec<Finding>, Vec<Finding>) {
    let mut rest = Vec::new();
    let mut unused = Vec::new();
    for finding in findings {
        if finding.antipattern == UNUSED_IGNORE_ID {
            unused.push(finding);
        } else {
            rest.push(finding);
        }
    }
    (rest, unused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use platypus_core::findings::finding;

    const TS: ScanEngine = ScanEngine::Backend {
        kind: FileKind::TypeScript,
    };
    const SQL: ScanEngine = ScanEngine::Backend {
        kind: FileKind::Sql,
    };

    fn arch_with_layers() -> ArchitecturePolicy {
        ArchitecturePolicy {
            present: true,
            layers_order: vec!["domain".into(), "transport".into()],
            api_pagination: Some("cursor".into()),
            ..Default::default()
        }
    }

    #[test]
    fn merge_drops_the_live_waiver_and_reports_the_stale_rule() {
        let content =
            "const q = `SELECT * FROM u WHERE id = ${id}`; // platypus-disable-line raw-sql-interpolation, swallowed-error\n";
        let raw = vec![finding("raw-sql-interpolation", "db.ts", "SELECT", 1.0)];
        let merged = merge_unused_ignores("db.ts", raw, content, TS, None);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].antipattern, UNUSED_IGNORE_ID);
        assert_eq!(merged[0].snippet, "platypus-disable-line swallowed-error");
    }

    #[test]
    fn words_that_are_not_rule_ids_are_never_reported() {
        let content = "// platypus-disable raw-sql-interpolation because legacy\nconst x = 1;\n";
        let merged = merge_unused_ignores("a.ts", Vec::new(), content, TS, None);
        let snippets: Vec<&str> = merged.iter().map(|f| f.snippet.as_str()).collect();
        assert_eq!(snippets, vec!["platypus-disable raw-sql-interpolation"]);
    }

    #[test]
    fn architecture_waivers_wait_for_loaded_architecture_policy() {
        let content = "// platypus-disable-line layer-boundary-violation\nconst x = 1;\n";
        assert!(merge_unused_ignores("a.ts", Vec::new(), content, TS, None).is_empty());
        let arch = arch_with_layers();
        let merged = merge_unused_ignores("a.ts", Vec::new(), content, TS, Some(&arch));
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].snippet,
            "platypus-disable-line layer-boundary-violation"
        );
    }

    #[test]
    fn sql_scan_leaves_ts_only_rule_waivers_alone() {
        let content = "-- platypus-disable jwt-unverified-decode, unbounded-select\nSELECT 1;\n";
        let merged = merge_unused_ignores("q.sql", Vec::new(), content, SQL, None);
        let snippets: Vec<&str> = merged.iter().map(|f| f.snippet.as_str()).collect();
        assert_eq!(snippets, vec!["platypus-disable unbounded-select"]);
    }
}
