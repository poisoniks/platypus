//! Observability scope checks (`observability`):
//! 24. `unstructured-console-log`
//! 25. `logged-sensitive-field`
//! 26. `missing-health-probe`

use once_cell::sync::Lazy;
use platypus_foundation::findings::{finding, Finding};
use regex::Regex;
use tree_sitter::{Node, Tree};

use crate::ast::{
    call_args, call_callee_text, callee_method, clip_snippet, node_line, node_snippet, node_text,
    unquote_py_string, unquote_string, walk_tree,
};
use crate::checks::contracts::{is_health_route, parse_dockerfile, parse_openapi};
use crate::lang::{classify_file, FileKind};

static SENSITIVE_IDENT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)^(?:password|passwd|secret|token|access_?token|refresh_?token|id_?token|api_?key|api_?secret|authorization|auth_?header|cookie|cookies|ssn|credit_?card|card_?number|cvv|cvc|private_?key|session_?id|bearer)$",
    )
    .unwrap()
});

static SENSITIVE_MEMBER_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(?:\breq\.headers\b|\brequest\.headers\b|x-api-key|authorization)")
        .unwrap()
});

fn is_logger_call_js(callee: &str) -> bool {
    let method = callee_method(callee);
    let obj = callee.rsplit_once('.').map(|(o, _)| o).unwrap_or("");
    matches!(
        method,
        "log" | "info" | "warn" | "error" | "debug" | "trace" | "fatal"
    ) && (obj == "console" || obj.to_ascii_lowercase().contains("log"))
}

fn is_logger_call_py(callee: &str) -> bool {
    if callee == "print" {
        return true;
    }
    let method = callee_method(callee);
    let obj = callee.rsplit_once('.').map(|(o, _)| o).unwrap_or("");
    matches!(
        method,
        "info" | "warning" | "warn" | "error" | "debug" | "critical" | "exception"
    ) && (obj.to_ascii_lowercase().contains("log") || obj == "logging")
}

fn arg_references_sensitive_js(arg: Node<'_>, src: &str) -> bool {
    let mut hit = false;
    walk_tree(arg, &mut |n| {
        if hit {
            return;
        }
        match n.kind() {
            "identifier" | "shorthand_property_identifier" | "property_identifier" => {
                // Only inspect property_identifier if it's a key in an object pair or member tail
                let name = node_text(n, src).trim();
                if SENSITIVE_IDENT_RE.is_match(name) {
                    hit = true;
                }
            }
            "member_expression" | "subscript_expression" => {
                let txt = node_text(n, src);
                if SENSITIVE_MEMBER_RE.is_match(txt) {
                    hit = true;
                }
            }
            _ => {}
        }
    });
    hit
}

fn arg_references_sensitive_py(arg: Node<'_>, src: &str) -> bool {
    let mut hit = false;
    walk_tree(arg, &mut |n| {
        if hit {
            return;
        }
        match n.kind() {
            "identifier" => {
                let name = node_text(n, src).trim();
                if SENSITIVE_IDENT_RE.is_match(name) {
                    hit = true;
                }
            }
            "attribute" | "subscript" => {
                let txt = node_text(n, src);
                if SENSITIVE_MEMBER_RE.is_match(txt) {
                    hit = true;
                }
            }
            _ => {}
        }
    });
    hit
}

pub fn check(
    kind: FileKind,
    content: &str,
    file_path: &str,
    tree: Option<&Tree>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    match kind {
        FileKind::TypeScript | FileKind::JavaScript => {
            if let Some(tree) = tree {
                check_js_ts(tree.root_node(), content, file_path, &mut out);
            }
        }
        FileKind::Python => {
            if let Some(tree) = tree {
                check_python(tree.root_node(), content, file_path, &mut out);
            }
        }
        FileKind::Dockerfile => check_dockerfile(content, file_path, &mut out),
        FileKind::OpenApi => check_openapi(content, file_path, &mut out),
        _ => {}
    }
    out
}

fn check_js_ts(root: Node<'_>, src: &str, file_path: &str, out: &mut Vec<Finding>) {
    walk_tree(root, &mut |node| {
        if node.kind() != "call_expression" {
            return;
        }
        let callee = call_callee_text(node, src);
        let args = call_args(node);

        if matches!(
            callee,
            "console.log" | "console.error" | "console.warn" | "console.info" | "console.debug"
        ) {
            out.push(finding(
                "unstructured-console-log",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }

        if is_logger_call_js(callee) && args.iter().any(|a| arg_references_sensitive_js(*a, src)) {
            out.push(finding(
                "logged-sensitive-field",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }
    });
}

fn check_python(root: Node<'_>, src: &str, file_path: &str, out: &mut Vec<Finding>) {
    walk_tree(root, &mut |node| {
        if node.kind() != "call" {
            return;
        }
        let callee = call_callee_text(node, src);
        let args = call_args(node);

        if callee == "print" {
            out.push(finding(
                "unstructured-console-log",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }

        if is_logger_call_py(callee) && args.iter().any(|a| arg_references_sensitive_py(*a, src)) {
            out.push(finding(
                "logged-sensitive-field",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }
    });
}

fn check_dockerfile(content: &str, file_path: &str, out: &mut Vec<Finding>) {
    let lines = parse_dockerfile(content);
    let has_healthcheck = lines.iter().any(|l| l.instruction == "HEALTHCHECK");
    if has_healthcheck {
        return;
    }
    if let Some(expose) = lines.iter().find(|l| l.instruction == "EXPOSE") {
        out.push(finding(
            "missing-health-probe",
            file_path,
            &clip_snippet(&expose.snippet, 120),
            expose.line as f64,
        ));
    }
}

fn check_openapi(content: &str, file_path: &str, out: &mut Vec<Finding>) {
    let spec = parse_openapi(content);
    if !spec.operations.is_empty() && !spec.has_health_path {
        out.push(finding(
            "missing-health-probe",
            file_path,
            "OpenAPI spec defines endpoints without a /health, /ready, or /live probe",
            spec.spec_line as f64,
        ));
    }
}

/// Cross-file check across a scanned directory: if any code file starts an
/// HTTP server (`app.listen`, `uvicorn.run`, etc.) and no scanned file defines
/// a health/readiness endpoint, report `missing-health-probe` on the listen call.
pub fn check_project_health_probe(files: &[(String, String)]) -> Vec<Finding> {
    let mut has_code_health_route = false;
    let mut server_bootstraps: Vec<(String, usize, String)> = Vec::new();

    for (file_path, content) in files {
        let kind = classify_file(file_path);
        if !kind.is_code() {
            continue;
        }
        let Some(tree) = crate::ast::parse_tree(kind, content) else {
            continue;
        };
        walk_tree(tree.root_node(), &mut |node| match kind {
            FileKind::TypeScript | FileKind::JavaScript => {
                if node.kind() == "call_expression" {
                    let callee = call_callee_text(node, content);
                    let method = callee_method(callee);
                    let args = call_args(node);
                    if matches!(method, "get" | "head" | "all" | "use") {
                        if let Some(first) = args.first() {
                            if first.kind() == "string"
                                && is_health_route(unquote_string(node_text(*first, content)))
                            {
                                has_code_health_route = true;
                            }
                        }
                    }
                    if callee.ends_with(".listen")
                        || callee == "Deno.serve"
                        || callee == "Bun.serve"
                    {
                        server_bootstraps.push((
                            file_path.clone(),
                            node_line(node),
                            node_snippet(node, content),
                        ));
                    }
                }
            }
            FileKind::Python => {
                if node.kind() == "decorator" {
                    let txt = node_text(node, content);
                    if is_health_route(txt) {
                        has_code_health_route = true;
                    }
                } else if node.kind() == "call" {
                    let callee = call_callee_text(node, content);
                    if matches!(callee, "uvicorn.run" | "app.run" | "web.run_app") {
                        server_bootstraps.push((
                            file_path.clone(),
                            node_line(node),
                            node_snippet(node, content),
                        ));
                    } else if matches!(callee_method(callee), "add_route" | "get") {
                        for arg in call_args(node) {
                            if arg.kind() == "string"
                                && is_health_route(unquote_py_string(node_text(arg, content)))
                            {
                                has_code_health_route = true;
                            }
                        }
                    }
                }
            }
            _ => {}
        });
    }

    if has_code_health_route {
        return Vec::new();
    }
    server_bootstraps
        .into_iter()
        .map(|(file_path, line, snip)| {
            finding("missing-health-probe", &file_path, &snip, line as f64)
        })
        .collect()
}
