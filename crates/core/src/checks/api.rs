//! API contract scope checks (`api`):
//! 20. `exposed-stack-trace`
//! 21. `unpaginated-collection-endpoint`
//! 22. `inconsistent-error-envelope`
//! 23. `orm-entity-direct-return`

use std::collections::{BTreeSet, HashMap};

use platypus_foundation::architecture::ArchitecturePolicy;
use platypus_foundation::findings::{finding, Finding};
use tree_sitter::{Node, Tree};

use crate::ast::{
    call_args, call_callee_text, callee_method, find_ancestor, line_snippet, node_line,
    node_snippet, node_text, unquote_py_string, unquote_string, walk_tree,
};
use crate::checks::contracts::{
    is_collection_route, parse_graphql_query_fields, parse_openapi,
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
    match kind {
        FileKind::TypeScript | FileKind::JavaScript => {
            if let Some(tree) = tree {
                check_js_ts(tree.root_node(), content, file_path, arch, &mut out);
            }
        }
        FileKind::Python => {
            if let Some(tree) = tree {
                check_python(tree.root_node(), content, file_path, arch, &mut out);
            }
        }
        FileKind::OpenApi => check_openapi(content, file_path, &mut out),
        FileKind::GraphQl => check_graphql(content, file_path, &mut out),
        _ => {}
    }
    out
}

fn has_pagination_hint(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "cursor",
        "nextcursor",
        "limit",
        "page",
        "pagesize",
        "page_size",
        "per_page",
        "offset",
        "after",
        "before",
        "first",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn classify_js_error_payload(arg: Node<'_>, src: &str) -> Option<String> {
    match arg.kind() {
        "string" | "template_string" => Some("plain-string".to_string()),
        "object" => {
            let mut keys = BTreeSet::new();
            for i in 0..arg.named_child_count() {
                if let Some(ch) = arg.named_child(i) {
                    match ch.kind() {
                        "pair" => {
                            if let Some(k) = ch.child_by_field_name("key") {
                                keys.insert(
                                    unquote_string(node_text(k, src).trim()).to_ascii_lowercase(),
                                );
                            }
                        }
                        "shorthand_property_identifier" => {
                            keys.insert(node_text(ch, src).trim().to_ascii_lowercase());
                        }
                        _ => {}
                    }
                }
            }
            if keys.is_empty() {
                return None;
            }
            if keys.contains("title") && (keys.contains("status") || keys.contains("type")) {
                return Some("rfc9457".to_string());
            }
            let joined = keys.into_iter().collect::<Vec<_>>().join(",");
            Some(format!("keys:{joined}"))
        }
        _ => None,
    }
}

fn is_orm_single_or_list_query_js(txt: &str) -> bool {
    (txt.contains("prisma.")
        || txt.contains("Model.")
        || txt.contains(".findById(")
        || txt.contains(".findOne(")
        || txt.contains(".findUnique(")
        || txt.contains(".findFirst("))
        && (txt.contains("findUnique(")
            || txt.contains("findFirst(")
            || txt.contains("findById(")
            || txt.contains("findOne(")
            || txt.contains("findMany("))
        && !txt.contains("select:")
        && !txt.contains("select :")
}

fn check_js_ts(
    root: Node<'_>,
    src: &str,
    file_path: &str,
    arch: Option<&ArchitecturePolicy>,
    out: &mut Vec<Finding>,
) {
    let mut error_shapes: Vec<(usize, String, String)> = Vec::new();
    // Track ORM result variable bindings per enclosing handler/function: var_name -> line
    let mut raw_orm_vars: HashMap<String, usize> = HashMap::new();

    walk_tree(root, &mut |node| {
        if node.kind() == "variable_declarator" {
            if let (Some(name_n), Some(val_n)) = (
                node.child_by_field_name("name"),
                node.child_by_field_name("value"),
            ) {
                let val_txt = node_text(val_n, src);
                if is_orm_single_or_list_query_js(val_txt) {
                    raw_orm_vars.insert(
                        node_text(name_n, src).trim().to_string(),
                        node_line(node),
                    );
                }
            }
        }

        if node.kind() != "call_expression" {
            return;
        }
        let callee = call_callee_text(node, src);
        let method = callee_method(callee);
        let args = call_args(node);
        let full_txt = node_text(node, src);

        // 1. exposed-stack-trace
        if matches!(method, "json" | "send") && (callee.contains("res.") || callee.contains("reply.") || callee.contains("c.")) {
            if args.iter().any(|a| {
                let t = node_text(*a, src);
                t.contains(".stack")
            }) {
                out.push(finding(
                    "exposed-stack-trace",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            }
        }

        // 2. unpaginated-collection-endpoint
        if method == "get" {
            if let Some(first) = args.first() {
                if first.kind() == "string" {
                    let route = unquote_string(node_text(*first, src));
                    if is_collection_route(route) {
                        let handler_txt: String = args
                            .iter()
                            .skip(1)
                            .map(|a| node_text(*a, src))
                            .collect::<Vec<_>>()
                            .join(" ");
                        if !has_pagination_hint(&handler_txt) {
                            out.push(finding(
                                "unpaginated-collection-endpoint",
                                file_path,
                                &node_snippet(node, src),
                                node_line(node) as f64,
                            ));
                        }
                    }
                }
            }
        }

        // 3. inconsistent-error-envelope: `res.status(4xx|5xx).json(...)` / `.send(...)`
        if matches!(method, "json" | "send")
            && (callee.contains(".status(") || callee.contains(".code("))
        {
            // Check status code is 4xx or 5xx
            let is_error_status = callee.contains("(4") || callee.contains("(5");
            if is_error_status {
                if let Some(arg) = args.first() {
                    if let Some(shape) = classify_js_error_payload(*arg, src) {
                        error_shapes.push((node_line(node), shape, node_snippet(node, src)));
                    }
                }
            }
        }

        // 4. orm-entity-direct-return
        if matches!(method, "json" | "send")
            && (callee.starts_with("res.") || callee.contains(".status("))
        {
            if let Some(arg) = args.first() {
                let arg_txt = node_text(*arg, src).trim();
                if arg.kind() == "identifier" {
                    if let Some(&orm_line) = raw_orm_vars.get(arg_txt) {
                        out.push(finding(
                            "orm-entity-direct-return",
                            file_path,
                            &line_snippet(src, orm_line),
                            orm_line as f64,
                        ));
                    }
                } else if is_orm_single_or_list_query_js(arg_txt) {
                    out.push(finding(
                        "orm-entity-direct-return",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                }
            }
        }
        let _ = full_txt;
    });

    // Emit inconsistent-error-envelope
    let preferred = arch
        .and_then(|a| a.api_error_envelope.as_deref())
        .map(|s| s.to_ascii_lowercase());
    if preferred.as_deref() == Some("rfc9457") {
        for (line, shape, snip) in error_shapes {
            if shape != "rfc9457" {
                out.push(finding("inconsistent-error-envelope", file_path, &snip, line as f64));
            }
        }
    } else if let Some((_, first_shape, _)) = error_shapes.first().cloned() {
        for (line, shape, snip) in error_shapes.into_iter().skip(1) {
            if shape != first_shape {
                out.push(finding("inconsistent-error-envelope", file_path, &snip, line as f64));
            }
        }
    }
}

fn classify_py_error_payload(arg: Node<'_>, src: &str) -> Option<String> {
    match arg.kind() {
        "string" => Some("plain-string".to_string()),
        "dictionary" => {
            let mut keys = BTreeSet::new();
            for i in 0..arg.named_child_count() {
                if let Some(ch) = arg.named_child(i) {
                    if ch.kind() == "pair" {
                        if let Some(k) = ch.child_by_field_name("key") {
                            keys.insert(
                                unquote_py_string(node_text(k, src)).to_ascii_lowercase(),
                            );
                        }
                    }
                }
            }
            if keys.is_empty() {
                return None;
            }
            if keys.contains("title") && (keys.contains("status") || keys.contains("type")) {
                return Some("rfc9457".to_string());
            }
            let joined = keys.into_iter().collect::<Vec<_>>().join(",");
            Some(format!("keys:{joined}"))
        }
        _ => None,
    }
}

fn check_python(
    root: Node<'_>,
    src: &str,
    file_path: &str,
    arch: Option<&ArchitecturePolicy>,
    out: &mut Vec<Finding>,
) {
    let mut error_shapes: Vec<(usize, String, String)> = Vec::new();

    walk_tree(root, &mut |node| match node.kind() {
        "decorated_definition" => {
            let mut get_route_line: Option<usize> = None;
            let mut has_response_model = false;
            let mut is_route = false;
            for i in 0..node.named_child_count() {
                if let Some(ch) = node.named_child(i) {
                    if ch.kind() == "decorator" {
                        let d_txt = node_text(ch, src).split('#').next().unwrap_or("").trim();
                        if d_txt.contains(".get(") || d_txt.contains(".post(") || d_txt.contains(".route(") {
                            is_route = true;
                        }
                        if d_txt.contains("response_model") {
                            has_response_model = true;
                        }
                        if d_txt.contains(".get(") {
                            if let Some(start) = d_txt.find('(') {
                                let inner = &d_txt[start + 1..];
                                if let Some(first_arg) = inner.split(',').next() {
                                    let route = unquote_py_string(first_arg.trim().trim_end_matches(')'));
                                    if is_collection_route(route) {
                                        get_route_line = Some(node_line(ch));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(def) = node.child_by_field_name("definition") {
                let def_txt = node_text(def, src);
                if let Some(line) = get_route_line {
                    if !has_pagination_hint(def_txt) {
                        out.push(finding(
                            "unpaginated-collection-endpoint",
                            file_path,
                            &line_snippet(src, line),
                            line as f64,
                        ));
                    }
                }
                if is_route && !has_response_model {
                    walk_tree(def, &mut |inner| {
                        if inner.kind() == "return_statement" {
                            let r_txt = node_text(inner, src);
                            if r_txt.contains(".query(")
                                || r_txt.contains(".objects.")
                                || r_txt.contains(".scalars(")
                            {
                                out.push(finding(
                                    "orm-entity-direct-return",
                                    file_path,
                                    &node_snippet(inner, src),
                                    node_line(inner) as f64,
                                ));
                            }
                        }
                    });
                }
            }
        }
        "call" => {
            let callee = call_callee_text(node, src);
            let args = call_args(node);
            let call_txt = node_text(node, src);

            // 1. exposed-stack-trace
            if callee == "traceback.format_exc" || callee == "traceback.format_exception" {
                if find_ancestor(node, &["return_statement"]).is_some()
                    || call_txt.contains("jsonify")
                {
                    out.push(finding(
                        "exposed-stack-trace",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                } else {
                    // Also check if an ancestor call is jsonify/JSONResponse/return
                    if let Some(ret) = find_ancestor(node, &["return_statement", "call"]) {
                        let r_txt = node_text(ret, src);
                        if r_txt.contains("jsonify") || r_txt.contains("JSONResponse") || r_txt.contains("return ") {
                            out.push(finding(
                                "exposed-stack-trace",
                                file_path,
                                &node_snippet(node, src),
                                node_line(node) as f64,
                            ));
                        }
                    }
                }
            } else if matches!(callee, "app.run" | "uvicorn.run" | "FastAPI") {
                let has_debug_true = args.iter().any(|a| {
                    a.kind() == "keyword_argument"
                        && a.child_by_field_name("name")
                            .map(|n| node_text(n, src).trim() == "debug")
                            .unwrap_or(false)
                        && a.child_by_field_name("value")
                            .map(|v| node_text(v, src).trim() == "True")
                            .unwrap_or(false)
                });
                if has_debug_true {
                    out.push(finding(
                        "exposed-stack-trace",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                }
            }

            // 2. inconsistent-error-envelope (JSONResponse(status_code=4xx/5xx, content=...))
            if callee == "JSONResponse" {
                let mut is_err = false;
                let mut content_node: Option<Node<'_>> = None;
                for arg in &args {
                    if arg.kind() == "keyword_argument" {
                        let name = arg
                            .child_by_field_name("name")
                            .map(|n| node_text(n, src).trim())
                            .unwrap_or("");
                        if let Some(val) = arg.child_by_field_name("value") {
                            let val_txt = node_text(val, src).trim();
                            if name == "status_code"
                                && (val_txt.starts_with('4') || val_txt.starts_with('5'))
                            {
                                is_err = true;
                            } else if name == "content" {
                                content_node = Some(val);
                            }
                        }
                    }
                }
                if is_err {
                    if let Some(cn) = content_node {
                        if let Some(shape) = classify_py_error_payload(cn, src) {
                            error_shapes.push((node_line(node), shape, node_snippet(node, src)));
                        }
                    }
                }
            }
        }
        _ => {}
    });

    let preferred = arch
        .and_then(|a| a.api_error_envelope.as_deref())
        .map(|s| s.to_ascii_lowercase());
    if preferred.as_deref() == Some("rfc9457") {
        for (line, shape, snip) in error_shapes {
            if shape != "rfc9457" {
                out.push(finding("inconsistent-error-envelope", file_path, &snip, line as f64));
            }
        }
    } else if let Some((_, first_shape, _)) = error_shapes.first().cloned() {
        for (line, shape, snip) in error_shapes.into_iter().skip(1) {
            if shape != first_shape {
                out.push(finding("inconsistent-error-envelope", file_path, &snip, line as f64));
            }
        }
    }
}

fn check_openapi(content: &str, file_path: &str, out: &mut Vec<Finding>) {
    let spec = parse_openapi(content);
    for op in spec.operations {
        if op.method == "get" && is_collection_route(&op.path) && !op.has_pagination_params {
            out.push(finding(
                "unpaginated-collection-endpoint",
                file_path,
                &op.snippet,
                op.line as f64,
            ));
        }
    }
}

fn check_graphql(content: &str, file_path: &str, out: &mut Vec<Finding>) {
    for field in parse_graphql_query_fields(content) {
        if field.return_type.trim_start().starts_with('[') && !has_pagination_hint(&field.args) {
            out.push(finding(
                "unpaginated-collection-endpoint",
                file_path,
                &field.snippet,
                field.line as f64,
            ));
        }
    }
}
