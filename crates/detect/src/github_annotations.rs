//! GitHub Actions workflow commands for `platypus detect --github`.
//!
//! One annotation per finding, on stdout. Encoding follows
//! https://docs.github.com/en/actions/using-workflows/workflow-commands-for-github-actions
//! : `%`, `\r`, `\n` in every value; `:` and `,` also in parameter values.

use std::path::{Path, PathBuf};

use platypus_core::findings::Finding;
use platypus_core::js::number_to_string;

pub const GITHUB_JSON_CONFLICT: &str = "Error: --github cannot be used with --json\n";
pub const GITHUB_LIST_RULES_CONFLICT: &str =
    "Error: --github annotates scan findings and cannot be used with --list-rules\n";

/// `%` first so a later replacement is not itself percent-encoded.
pub fn escape_data(value: &str) -> String {
    value
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

pub fn escape_property(value: &str) -> String {
    escape_data(value).replace(':', "%3A").replace(',', "%2C")
}

/// Advisory findings are a GitHub `notice` and a SARIF `note`. Either the
/// `advisory` flag or severity `advisory`.
///
/// Shared by `--github`, `--sarif`, and the text-mode split.
pub fn is_advisory(finding: &Finding) -> bool {
    finding.advisory == Some(true) || finding.severity == "advisory"
}

/// `notice` for an advisory, `error` when severity is `error`, otherwise
/// `warning`. `--sarif` uses this split and maps `notice` to `note`.
pub fn workflow_command(finding: &Finding) -> &'static str {
    if is_advisory(finding) {
        "notice"
    } else if finding.severity == "error" {
        "error"
    } else {
        "warning"
    }
}

fn strip_root(path: &Path, root: &Path) -> Option<String> {
    path.strip_prefix(root).ok().and_then(|rel| {
        if rel.as_os_str().is_empty() {
            None
        } else {
            Some(rel.to_string_lossy().replace('\\', "/"))
        }
    })
}

/// Path a finding should be reported at: relative to `GITHUB_WORKSPACE` when
/// that is a prefix, else relative to cwd. URLs and empty paths stay as given.
///
/// Shared by `--github` and `--sarif`.
pub fn annotation_file(file: &str, cwd: &str, workspace: Option<&str>) -> String {
    if file.is_empty() || file.contains("://") {
        return file.replace('\\', "/");
    }
    let file_path = Path::new(file);
    let abs: PathBuf = if file_path.is_absolute() {
        file_path.to_path_buf()
    } else {
        Path::new(cwd).join(file_path)
    };
    if let Some(ws) = workspace.filter(|s| !s.is_empty()) {
        if let Some(rel) = strip_root(&abs, Path::new(ws)) {
            return rel;
        }
    }
    if let Some(rel) = strip_root(&abs, Path::new(cwd)) {
        return rel;
    }
    file.replace('\\', "/")
}

fn annotation_line(line: f64) -> Option<String> {
    if line == 0.0 || !line.is_finite() {
        None
    } else {
        Some(number_to_string(line))
    }
}

fn annotation_message(finding: &Finding) -> String {
    let mut msg = format!("[{}]", finding.antipattern);
    if !finding.snippet.is_empty() {
        msg.push(' ');
        msg.push_str(&finding.snippet);
    }
    if !finding.description.is_empty() {
        msg.push('\n');
        msg.push_str(&finding.description);
    }
    msg
}

pub fn format_annotation(finding: &Finding, cwd: &str, workspace: Option<&str>) -> String {
    let command = workflow_command(finding);
    let mut props: Vec<String> = Vec::new();
    let file = annotation_file(&finding.file, cwd, workspace);
    if !file.is_empty() {
        props.push(format!("file={}", escape_property(&file)));
    }
    if let Some(line) = annotation_line(finding.line) {
        props.push(format!("line={}", escape_property(&line)));
    }
    if !finding.name.is_empty() {
        props.push(format!("title={}", escape_property(&finding.name)));
    }
    let value = escape_data(&annotation_message(finding));
    if props.is_empty() {
        format!("::{command}::{value}")
    } else {
        format!("::{command} {}::{value}", props.join(","))
    }
}

/// One workflow command per finding, in scan order. Empty when there are
/// none. Always a trailing newline when there is at least one annotation.
pub fn format_github_annotations(
    findings: &[Finding],
    cwd: &str,
    workspace: Option<&str>,
) -> String {
    let mut out = String::new();
    for finding in findings {
        out.push_str(&format_annotation(finding, cwd, workspace));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use platypus_core::findings::finding;

    #[test]
    fn data_encodes_percent_and_newlines_but_keeps_colon_comma() {
        assert_eq!(escape_data("a%b\nc,d:e\r"), "a%25b%0Ac,d:e%0D");
    }

    #[test]
    fn properties_also_encode_colon_and_comma() {
        assert_eq!(escape_property("C:\\x,y"), "C%3A\\x%2Cy");
        assert_eq!(escape_property("a%b"), "a%25b");
    }

    #[test]
    fn percent_is_encoded_before_other_escapes() {
        assert_eq!(escape_data("%0A"), "%250A");
        assert_eq!(escape_property("%3A"), "%253A");
    }

    #[test]
    fn warning_omits_line_zero_and_relativizes_to_cwd() {
        let f = finding("swallowed-error", "/repo/src/orders.ts", "catch (e) {}", 0.0);
        let line = format_annotation(&f, "/repo", None);
        assert!(line.starts_with(
            "::warning file=src/orders.ts,title=Swallowed exception or rejected promise::"
        ));
        assert!(!line.contains("line="));
        assert!(line.contains("[swallowed-error] catch (e) {}%0A"));
        assert!(line.contains("Empty catch/except block"));
    }

    #[test]
    fn warning_includes_a_real_line() {
        let f = finding("swallowed-error", "orders.ts", "snip", 12.0);
        let line = format_annotation(&f, "/repo", None);
        assert!(line.contains("file=orders.ts"));
        assert!(line.contains("line=12"));
        assert!(line.starts_with("::warning "));
    }

    #[test]
    fn nan_and_infinite_lines_are_omitted() {
        let mut f = finding("swallowed-error", "a.ts", "s", 1.0);
        f.line = f64::NAN;
        assert!(!format_annotation(&f, "/x", None).contains("line="));
        f.line = f64::INFINITY;
        assert!(!format_annotation(&f, "/x", None).contains("line="));
    }

    #[test]
    fn advisory_is_a_notice_and_error_is_an_error() {
        let adv = finding("unstructured-console-log", "log.ts", "console.log", 3.0);
        assert!(format_annotation(&adv, "/x", None).starts_with("::notice "));
        let err = finding("raw-sql-interpolation", "db.ts", "SELECT", 8.0);
        assert!(format_annotation(&err, "/x", None).starts_with("::error "));
    }

    #[test]
    fn github_workspace_wins_over_cwd() {
        let f = finding("swallowed-error", "/ws/packages/api/src/orders.ts", "snip", 2.0);
        let line = format_annotation(&f, "/ws/packages/api", Some("/ws"));
        assert!(line.contains("file=packages/api/src/orders.ts"));
        assert!(!line.contains("file=/ws/"));
    }

    #[test]
    fn relative_file_joins_cwd_before_stripping_workspace() {
        let f = finding("swallowed-error", "src/orders.ts", "snip", 1.0);
        let line = format_annotation(&f, "/ws/packages/api", Some("/ws"));
        assert!(line.contains("file=packages/api/src/orders.ts"));
    }

    #[test]
    fn urls_are_not_rewritten() {
        let f = finding("swallowed-error", "https://example.com/x", "snip", 1.0);
        let line = format_annotation(&f, "/repo", Some("/repo"));
        assert!(line.contains("file=https%3A//example.com/x"));
    }

    #[test]
    fn title_and_file_escape_colon_and_comma() {
        let mut f = finding("swallowed-error", "src/a,b.ts", "k:v,w", 1.0);
        f.name = "A, B: C".into();
        let line = format_annotation(&f, "/repo", None);
        assert!(line.contains("file=src/a%2Cb.ts"));
        assert!(line.contains("title=A%2C B%3A C"));
        assert!(line.contains("[swallowed-error] k:v,w%0A"));
    }

    #[test]
    fn catalog_is_one_line_per_finding_in_order() {
        let findings = vec![
            finding("swallowed-error", "a.ts", "one", 1.0),
            finding("unstructured-console-log", "a.ts", "two", 2.0),
        ];
        let text = format_github_annotations(&findings, "/x", None);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("::warning "));
        assert!(lines[1].starts_with("::notice "));
        assert!(text.ends_with('\n'));
        assert_eq!(format_github_annotations(&[], "/x", None), "");
    }
}
