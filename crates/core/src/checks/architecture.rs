//! Architecture scope checks (`architecture`):
//! 27. `layer-boundary-violation`
//! 28. `god-service-file`
//! 29. `circular-module-import`
//! 30. `architecture-token-drift`

use std::collections::{BTreeMap, BTreeSet};

use once_cell::sync::Lazy;
use platypus_foundation::architecture::ArchitecturePolicy;
use platypus_foundation::findings::{finding, Finding};
use regex::Regex;
use tree_sitter::Tree;

use crate::ast::{
    call_args, call_callee_text, callee_method, clip_snippet, extract_imports, line_snippet,
    node_line, node_snippet, node_text, walk_tree,
};
use crate::lang::FileKind;

pub fn check(
    kind: FileKind,
    content: &str,
    file_path: &str,
    tree: Option<&Tree>,
    arch: Option<&ArchitecturePolicy>,
) -> Vec<Finding> {
    let mut out = Vec::new();

    if let Some(policy) = arch {
        if policy.has_layers() && kind.is_code() {
            check_layer_boundaries(content, file_path, policy, &mut out);
        }
        if policy.has_conventions() {
            check_token_drift(kind, content, file_path, tree, policy, &mut out);
        }
    }

    if kind.is_code() {
        check_god_service_file(kind, content, file_path, tree, &mut out);
    }

    out
}

fn check_layer_boundaries(
    content: &str,
    file_path: &str,
    policy: &ArchitecturePolicy,
    out: &mut Vec<Finding>,
) {
    let Some((from_idx, from_layer)) = policy.layer_for_path(file_path) else {
        return;
    };
    for imp in extract_imports(content, file_path) {
        if let Some((to_idx, to_layer)) = policy.layer_for_import(file_path, &imp.specifier) {
            if to_idx > from_idx {
                let mut f = finding(
                    "layer-boundary-violation",
                    file_path,
                    &clip_snippet(&imp.snippet, 120),
                    imp.line as f64,
                );
                f.description = format!(
                    "Layer `{from_layer}` (index {from_idx}) imports `{to_layer}` (index {to_idx}) via `{}`. {}",
                    imp.specifier, f.description
                );
                out.push(f);
            }
        }
    }
}

fn count_code_lines(content: &str, kind: FileKind) -> usize {
    let line_comment = match kind {
        FileKind::Python => "#",
        _ => "//",
    };
    content
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with(line_comment)
        })
        .count()
}

fn check_god_service_file(
    kind: FileKind,
    content: &str,
    file_path: &str,
    tree: Option<&Tree>,
    out: &mut Vec<Finding>,
) {
    let code_lines = count_code_lines(content, kind);
    let imports = extract_imports(content, file_path).len();
    let mut exports_or_defs = 0usize;

    if let Some(tree) = tree {
        let root = tree.root_node();
        match kind {
            FileKind::TypeScript | FileKind::JavaScript => {
                for i in 0..root.named_child_count() {
                    if let Some(ch) = root.named_child(i) {
                        if ch.kind() == "export_statement" {
                            exports_or_defs += 1;
                        }
                    }
                }
            }
            FileKind::Python => {
                for i in 0..root.named_child_count() {
                    if let Some(ch) = root.named_child(i) {
                        if ch.kind() == "function_definition"
                            || (ch.kind() == "decorated_definition"
                                && ch
                                    .child_by_field_name("definition")
                                    .map(|d| d.kind() == "function_definition")
                                    .unwrap_or(false))
                        {
                            exports_or_defs += 1;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if code_lines > 400 || exports_or_defs > 12 || imports > 15 {
        let summary = format!(
            "{code_lines} code lines, {exports_or_defs} exports/handlers, {imports} imports"
        );
        out.push(finding("god-service-file", file_path, &summary, 1.0));
    }
}

static SQL_SERIAL_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b(?:BIGSERIAL|SMALLSERIAL|SERIAL|AUTO_INCREMENT|GEN_RANDOM_UUID\s*\(\s*\))\b").unwrap());
static SQL_OFFSET_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\bOFFSET\s+(?:\d+|\$\d+|:\w+|\?)").unwrap());

fn check_token_drift(
    kind: FileKind,
    content: &str,
    file_path: &str,
    tree: Option<&Tree>,
    policy: &ArchitecturePolicy,
    out: &mut Vec<Finding>,
) {
    let wants_cursor = matches!(
        policy.api_pagination.as_deref().map(str::to_ascii_lowercase).as_deref(),
        Some("cursor" | "keyset")
    );
    let wants_ordered_uuid = matches!(
        policy.id_format.as_deref().map(str::to_ascii_lowercase).as_deref(),
        Some("uuidv7" | "ulid")
    );
    let declared_logger = policy
        .logging
        .as_deref()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let has_timeout_budget = policy.default_timeout_ms.is_some_and(|ms| ms > 0);

    match kind {
        FileKind::TypeScript | FileKind::JavaScript => {
            if !declared_logger.is_empty() {
                for imp in extract_imports(content, file_path) {
                    let spec = imp.specifier.to_ascii_lowercase();
                    let competing = (declared_logger.contains("pino")
                        && (spec == "winston" || spec == "bunyan"))
                        || (declared_logger.contains("winston")
                            && (spec == "pino" || spec == "bunyan"));
                    if competing {
                        out.push(finding(
                            "architecture-token-drift",
                            file_path,
                            &clip_snippet(&imp.snippet, 120),
                            imp.line as f64,
                        ));
                    }
                }
            }
            if let Some(tree) = tree {
                walk_tree(tree.root_node(), &mut |node| {
                    if node.kind() != "call_expression" {
                        return;
                    }
                    let callee = call_callee_text(node, content);
                    let method = callee_method(callee);
                    let args = call_args(node);
                    let args_txt: String = args
                        .iter()
                        .map(|a| node_text(*a, content))
                        .collect::<Vec<_>>()
                        .join(" ");

                    if wants_ordered_uuid
                        && matches!(callee, "randomUUID" | "crypto.randomUUID" | "uuidv4" | "uuid.v4")
                    {
                        out.push(finding(
                            "architecture-token-drift",
                            file_path,
                            &node_snippet(node, content),
                            node_line(node) as f64,
                        ));
                    }

                    if wants_cursor
                        && matches!(method, "findMany" | "findAll")
                        && (args_txt.contains("skip:") || args_txt.contains("offset:"))
                        && !args_txt.contains("cursor:")
                    {
                        out.push(finding(
                            "architecture-token-drift",
                            file_path,
                            &node_snippet(node, content),
                            node_line(node) as f64,
                        ));
                    }

                    if has_timeout_budget
                        && (args_txt.contains("timeout: 0")
                            || args_txt.contains("timeout: Infinity")
                            || (callee == "AbortSignal.timeout" && args_txt.trim() == "0"))
                    {
                        out.push(finding(
                            "architecture-token-drift",
                            file_path,
                            &node_snippet(node, content),
                            node_line(node) as f64,
                        ));
                    }
                });
            }
        }
        FileKind::Python => {
            if let Some(tree) = tree {
                walk_tree(tree.root_node(), &mut |node| {
                    if node.kind() != "call" {
                        return;
                    }
                    let callee = call_callee_text(node, content);
                    let args = call_args(node);
                    let args_txt: String = args
                        .iter()
                        .map(|a| node_text(*a, content))
                        .collect::<Vec<_>>()
                        .join(" ");

                    if wants_ordered_uuid && matches!(callee, "uuid.uuid4" | "uuid4") {
                        out.push(finding(
                            "architecture-token-drift",
                            file_path,
                            &node_snippet(node, content),
                            node_line(node) as f64,
                        ));
                    }

                    if declared_logger.contains("structlog") && callee == "logging.basicConfig" {
                        out.push(finding(
                            "architecture-token-drift",
                            file_path,
                            &node_snippet(node, content),
                            node_line(node) as f64,
                        ));
                    }

                    if has_timeout_budget
                        && (args_txt.contains("timeout=None") || args_txt.contains("timeout=0"))
                    {
                        out.push(finding(
                            "architecture-token-drift",
                            file_path,
                            &node_snippet(node, content),
                            node_line(node) as f64,
                        ));
                    }
                });
            }
        }
        FileKind::Sql => {
            for (idx, raw) in content.lines().enumerate() {
                let code = raw.split("--").next().unwrap_or("");
                if (wants_ordered_uuid && SQL_SERIAL_RE.is_match(code))
                    || (wants_cursor && SQL_OFFSET_RE.is_match(code))
                {
                    out.push(finding(
                        "architecture-token-drift",
                        file_path,
                        &line_snippet(content, idx + 1),
                        (idx + 1) as f64,
                    ));
                }
            }
        }
        FileKind::Prisma => {
            if wants_ordered_uuid {
                for (idx, raw) in content.lines().enumerate() {
                    let code = raw.split("//").next().unwrap_or("");
                    if code.contains("@default(autoincrement())")
                        || code.contains("@default(uuid())")
                        || code.contains("@default(uuid(4))")
                    {
                        out.push(finding(
                            "architecture-token-drift",
                            file_path,
                            &line_snippet(content, idx + 1),
                            (idx + 1) as f64,
                        ));
                    }
                }
            }
        }
        _ => {}
    }
}

/// Detect canonical circular import cycles across a scanned module graph.
///
/// `edges` is `(file_path, Vec<(imported_file_path, import_line)>)`.
/// Each distinct elementary cycle is reported once on its lexicographically
/// smallest member at the import line leading into the cycle.
pub fn check_circular_imports(edges: &[(String, Vec<(String, usize)>)]) -> Vec<Finding> {
    let mut adj: BTreeMap<&str, Vec<(&str, usize)>> = BTreeMap::new();
    for (file, deps) in edges {
        let list: Vec<(&str, usize)> = deps.iter().map(|(d, l)| (d.as_str(), *l)).collect();
        adj.insert(file.as_str(), list);
    }

    let nodes: Vec<&str> = adj.keys().copied().collect();
    let mut out = Vec::new();
    let mut reported_cycles: BTreeSet<Vec<String>> = BTreeSet::new();

    for &start in &nodes {
        let mut stack: Vec<(&str, usize)> = vec![(start, 0)];
        let mut on_stack: BTreeSet<&str> = BTreeSet::new();
        on_stack.insert(start);
        let mut visited_from_start: BTreeSet<&str> = BTreeSet::new();

        fn dfs<'a>(
            start: &'a str,
            cur: &'a str,
            adj: &BTreeMap<&'a str, Vec<(&'a str, usize)>>,
            stack: &mut Vec<(&'a str, usize)>,
            on_stack: &mut BTreeSet<&'a str>,
            visited: &mut BTreeSet<&'a str>,
            reported: &mut BTreeSet<Vec<String>>,
            out: &mut Vec<Finding>,
        ) {
            let Some(neighbors) = adj.get(cur) else {
                return;
            };
            for &(next, imp_line) in neighbors {
                // Canonical order: only traverse nodes >= start so each cycle is discovered once at its min node.
                if next < start {
                    continue;
                }
                if next == start {
                    let first_line = stack.get(1).map(|(_, l)| *l).unwrap_or(imp_line).max(1);
                    let cycle_nodes: Vec<String> = stack
                        .iter()
                        .map(|(n, _)| (*n).to_string())
                        .collect();
                    if reported.insert(cycle_nodes.clone()) {
                        let names: Vec<&str> = cycle_nodes
                            .iter()
                            .map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p.as_str()))
                            .collect();
                        let chain = format!(
                            "{} -> {}",
                            names.join(" -> "),
                            names.first().copied().unwrap_or("")
                        );
                        out.push(finding(
                            "circular-module-import",
                            start,
                            &clip_snippet(&chain, 120),
                            first_line as f64,
                        ));
                    }
                    continue;
                }
                if !on_stack.contains(next) && !visited.contains(next) {
                    on_stack.insert(next);
                    stack.push((next, imp_line));
                    dfs(start, next, adj, stack, on_stack, visited, reported, out);
                    stack.pop();
                    on_stack.remove(next);
                    visited.insert(next);
                }
            }
        }

        dfs(
            start,
            start,
            &adj,
            &mut stack,
            &mut on_stack,
            &mut visited_from_start,
            &mut reported_cycles,
            &mut out,
        );
    }

    out
}
