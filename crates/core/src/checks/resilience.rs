//! Resilience scope checks (`resilience`):
//! 8. `swallowed-error`
//! 9. `missing-outbound-timeout`
//! 10. `unbounded-retry-loop`
//! 11. `blocking-io-in-async`
//! 12. `missing-graceful-shutdown`
//! 13. `non-idempotent-webhook-handler`

use std::collections::HashSet;

use platypus_foundation::findings::{finding, Finding};
use tree_sitter::{Node, Tree};

use crate::ast::{
    call_args, call_callee_text, callee_method, find_ancestor, is_inside_async_fn, node_line,
    node_snippet, node_text, unquote_py_string, unquote_string, walk_tree,
};
use crate::lang::FileKind;

pub fn check(
    kind: FileKind,
    content: &str,
    file_path: &str,
    tree: Option<&Tree>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    let Some(tree) = tree else {
        return out;
    };
    match kind {
        FileKind::TypeScript | FileKind::JavaScript => {
            check_js_ts(tree.root_node(), content, file_path, kind, &mut out);
        }
        FileKind::Python => {
            check_python(tree.root_node(), content, file_path, &mut out);
        }
        _ => {}
    }
    out
}

fn non_comment_children<'a>(node: Node<'a>) -> Vec<Node<'a>> {
    (0..node.named_child_count())
        .filter_map(|i| node.named_child(i))
        .filter(|c| c.kind() != "comment")
        .collect()
}

fn enclosing_fn_name_js(node: Node<'_>, src: &str) -> Option<String> {
    let fn_node = find_ancestor(
        node,
        &[
            "function_declaration",
            "function_expression",
            "method_definition",
            "variable_declarator",
        ],
    )?;
    fn_node
        .child_by_field_name("name")
        .map(|n| node_text(n, src).trim().to_string())
        .filter(|s| !s.is_empty())
}

fn is_sync_blocking_js(callee: &str) -> bool {
    let method = callee_method(callee);
    matches!(
        method,
        "readFileSync"
            | "writeFileSync"
            | "appendFileSync"
            | "existsSync"
            | "statSync"
            | "lstatSync"
            | "mkdirSync"
            | "readdirSync"
            | "rmSync"
            | "unlinkSync"
            | "copyFileSync"
            | "execSync"
            | "execFileSync"
            | "spawnSync"
            | "pbkdf2Sync"
            | "scryptSync"
            | "randomFillSync"
    )
}

fn is_webhook_route(route: &str) -> bool {
    let lower = route.to_ascii_lowercase();
    lower.contains("webhook") || lower.contains("/hooks/") || lower.ends_with("/hooks")
}

fn has_mutation_js(txt: &str) -> bool {
    [
        ".create(",
        ".insert(",
        ".update(",
        ".delete(",
        ".save(",
        ".upsert(",
        ".charge(",
        ".publish(",
        ".sendMail(",
    ]
    .iter()
    .any(|m| txt.contains(m))
}

fn has_idempotency_guard(txt: &str) -> bool {
    let code_only: String = txt
        .lines()
        .map(|l| {
            let no_sl = l.split("//").next().unwrap_or(l);
            no_sl.split('#').next().unwrap_or(no_sl)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let lower = code_only.to_ascii_lowercase();
    [
        "idempoten",
        "eventid",
        "event_id",
        "deliveryid",
        "delivery_id",
        "webhookevent",
        "webhook_event",
        "processedevent",
        "processed_event",
        "onconflict",
        "on_conflict",
        ".upsert(",
        "dedup",
        ".exists(",
    ]
    .iter()
    .any(|g| lower.contains(g))
}

fn check_js_ts(
    root: Node<'_>,
    src: &str,
    file_path: &str,
    kind: FileKind,
    out: &mut Vec<Finding>,
) {
    let has_shutdown_signal =
        src.contains("SIGTERM") || src.contains("SIGINT") || src.contains("beforeExit");

    // Collect HTTP client instances configured with a timeout (e.g. `const c = axios.create({ timeout: 4000 })`)
    let mut timed_clients: HashSet<String> = HashSet::new();
    walk_tree(root, &mut |node| {
        if node.kind() == "variable_declarator" {
            if let (Some(name_n), Some(val_n)) = (
                node.child_by_field_name("name"),
                node.child_by_field_name("value"),
            ) {
                let val_txt = node_text(val_n, src);
                if (val_txt.contains("axios.create") || val_txt.contains("got.extend"))
                    && (val_txt.contains("timeout") || val_txt.contains("signal"))
                {
                    timed_clients.insert(node_text(name_n, src).trim().to_string());
                }
            }
        }
    });

    walk_tree(root, &mut |node| match node.kind() {
        "catch_clause" => {
            if let Some(body) = node.child_by_field_name("body") {
                if non_comment_children(body).is_empty() {
                    // Report on the line where `catch` sits or the closing line if multiline comment-only
                    let line = if let Some(comment) = (0..body.named_child_count())
                        .filter_map(|i| body.named_child(i))
                        .find(|c| c.kind() == "comment")
                    {
                        node_line(comment)
                    } else {
                        node_line(node)
                    };
                    out.push(finding(
                        "swallowed-error",
                        file_path,
                        &node_snippet(node, src),
                        line as f64,
                    ));
                }
            }
        }
        "while_statement" => {
            if let Some(cond) = node.child_by_field_name("condition") {
                let c_txt = node_text(cond, src).trim();
                let body_txt = node
                    .child_by_field_name("body")
                    .map(|b| node_text(b, src))
                    .unwrap_or("");
                if (c_txt == "(true)" || c_txt == "true")
                    && body_txt.contains("try")
                    && body_txt.contains("catch")
                    && !body_txt.contains("break")
                {
                    out.push(finding(
                        "unbounded-retry-loop",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                }
            }
        }
        "call_expression" => {
            let callee = call_callee_text(node, src);
            let method = callee_method(callee);
            let args = call_args(node);

            // 1. swallowed-error: `.catch(() => {})` or `.catch(() => null)`
            if method == "catch" && args.len() == 1 {
                let cb = args[0];
                if matches!(cb.kind(), "arrow_function" | "function_expression" | "function") {
                    if let Some(body) = cb.child_by_field_name("body") {
                        let empty_block = body.kind() == "statement_block"
                            && non_comment_children(body).is_empty();
                        let noop_expr = matches!(
                            node_text(body, src).trim(),
                            "null" | "undefined" | "void 0"
                        );
                        if empty_block || noop_expr {
                            out.push(finding(
                                "swallowed-error",
                                file_path,
                                &node_snippet(node, src),
                                node_line(node) as f64,
                            ));
                        }
                    }
                }
            }

            // 2. missing-outbound-timeout
            let is_fetch = callee == "fetch" || callee == "globalThis.fetch";
            let is_http_lib = matches!(
                callee,
                "axios"
                    | "axios.get"
                    | "axios.post"
                    | "axios.put"
                    | "axios.patch"
                    | "axios.delete"
                    | "axios.head"
                    | "axios.request"
                    | "got"
                    | "got.get"
                    | "got.post"
                    | "undici.request"
            );
            let is_untimed_client = callee
                .split('.')
                .next()
                .map(|obj| timed_clients.contains(obj))
                .unwrap_or(false);
            if (is_fetch || is_http_lib) && !is_untimed_client {
                let args_txt: String = args
                    .iter()
                    .map(|a| node_text(*a, src))
                    .collect::<Vec<_>>()
                    .join(" ");
                let has_timeout = args_txt.contains("signal")
                    || args_txt.contains("timeout")
                    || args_txt.contains("headersTimeout")
                    || args_txt.contains("bodyTimeout");
                if !has_timeout {
                    out.push(finding(
                        "missing-outbound-timeout",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                }
            }

            // 3. unbounded-retry-loop (recursive self-call inside catch block without bound)
            if let Some(catch_node) = find_ancestor(node, &["catch_clause"]) {
                if let Some(fn_name) = enclosing_fn_name_js(node, src) {
                    if callee == fn_name {
                        let catch_txt = node_text(catch_node, src);
                        let has_bound = catch_txt.contains("throw")
                            || catch_txt.contains("if (")
                            || catch_txt.contains("if(");
                        if !has_bound {
                            out.push(finding(
                                "unbounded-retry-loop",
                                file_path,
                                &node_snippet(node, src),
                                node_line(node) as f64,
                            ));
                        }
                    }
                }
            }

            // 4. blocking-io-in-async
            if is_sync_blocking_js(callee) && is_inside_async_fn(node, src, kind) {
                out.push(finding(
                    "blocking-io-in-async",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            }

            // 5. missing-graceful-shutdown
            if !has_shutdown_signal
                && (callee.ends_with(".listen") || callee == "Deno.serve" || callee == "Bun.serve")
            {
                out.push(finding(
                    "missing-graceful-shutdown",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            }

            // 6. non-idempotent-webhook-handler
            if matches!(method, "post" | "put" | "patch") {
                if let Some(first) = args.first() {
                    if first.kind() == "string" {
                        let route = unquote_string(node_text(*first, src));
                        if is_webhook_route(route) {
                            let handler_txt: String = args
                                .iter()
                                .skip(1)
                                .map(|a| node_text(*a, src))
                                .collect::<Vec<_>>()
                                .join(" ");
                            if has_mutation_js(&handler_txt)
                                && !has_idempotency_guard(&handler_txt)
                            {
                                out.push(finding(
                                    "non-idempotent-webhook-handler",
                                    file_path,
                                    &node_snippet(node, src),
                                    node_line(node) as f64,
                                ));
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    });
}

fn check_python(root: Node<'_>, src: &str, file_path: &str, out: &mut Vec<Finding>) {
    let has_shutdown_signal = src.contains("SIGTERM")
        || src.contains("SIGINT")
        || src.contains("signal.signal")
        || src.contains("lifespan");

    // Track `httpx.Client(timeout=...)` / `httpx.AsyncClient(timeout=...)` variable bindings
    let mut timed_clients: HashSet<String> = HashSet::new();
    let mut untimed_clients: HashSet<String> = HashSet::new();
    walk_tree(root, &mut |node| {
        if node.kind() == "with_item" {
            let txt = node_text(node, src);
            if (txt.contains("httpx.Client") || txt.contains("httpx.AsyncClient"))
                && txt.contains(" as ")
            {
                if let Some(alias) = txt.rsplit(" as ").next() {
                    let var = alias.trim().to_string();
                    if txt.contains("timeout=") {
                        timed_clients.insert(var);
                    } else {
                        untimed_clients.insert(var);
                    }
                }
            }
        } else if node.kind() == "assignment" {
            if let (Some(l), Some(r)) = (
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
            ) {
                let r_txt = node_text(r, src);
                if r_txt.contains("httpx.Client") || r_txt.contains("httpx.AsyncClient") {
                    let var = node_text(l, src).trim().to_string();
                    if r_txt.contains("timeout=") {
                        timed_clients.insert(var);
                    } else {
                        untimed_clients.insert(var);
                    }
                }
            }
        }
    });

    walk_tree(root, &mut |node| match node.kind() {
        "except_clause" => {
            // Find the block child inside except_clause
            let block = (0..node.named_child_count())
                .filter_map(|i| node.named_child(i))
                .find(|c| c.kind() == "block");
            if let Some(block) = block {
                let stmts = non_comment_children(block);
                let only_noop = !stmts.is_empty()
                    && stmts.iter().all(|s| {
                        s.kind() == "pass_statement"
                            || (s.kind() == "expression_statement"
                                && node_text(*s, src).trim() == "...")
                    });
                if only_noop {
                    out.push(finding(
                        "swallowed-error",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                }
            }
        }
        "while_statement" => {
            if let Some(cond) = node.child_by_field_name("condition") {
                if node_text(cond, src).trim() == "True" {
                    let body_txt = node
                        .child_by_field_name("body")
                        .map(|b| node_text(b, src))
                        .unwrap_or("");
                    if body_txt.contains("try:")
                        && body_txt.contains("except")
                        && !body_txt.contains("break")
                    {
                        out.push(finding(
                            "unbounded-retry-loop",
                            file_path,
                            &node_snippet(node, src),
                            node_line(node) as f64,
                        ));
                    }
                }
            }
        }
        "decorated_definition" => {
            let mut webhook_line: Option<usize> = None;
            for i in 0..node.named_child_count() {
                if let Some(ch) = node.named_child(i) {
                    if ch.kind() == "decorator" {
                        let d_txt = node_text(ch, src);
                        if (d_txt.contains(".post(")
                            || d_txt.contains(".put(")
                            || d_txt.contains(".route("))
                            && is_webhook_route(d_txt)
                        {
                            webhook_line = Some(node_line(ch));
                        }
                    }
                }
            }
            if let Some(line) = webhook_line {
                if let Some(def) = node.child_by_field_name("definition") {
                    let body_txt = node_text(def, src);
                    if (body_txt.contains(".insert(")
                        || body_txt.contains(".update(")
                        || body_txt.contains(".delete(")
                        || body_txt.contains(".add(")
                        || body_txt.contains(".commit(")
                        || body_txt.contains(".create("))
                        && !has_idempotency_guard(body_txt)
                    {
                        out.push(finding(
                            "non-idempotent-webhook-handler",
                            file_path,
                            &crate::ast::line_snippet(src, line),
                            line as f64,
                        ));
                    }
                }
            }
        }
        "call" => {
            let callee = call_callee_text(node, src);
            let args = call_args(node);
            let args_txt: String = args
                .iter()
                .map(|a| node_text(*a, src))
                .collect::<Vec<_>>()
                .join(" ");

            // 1. missing-outbound-timeout
            let is_direct_http = matches!(
                callee,
                "requests.get"
                    | "requests.post"
                    | "requests.put"
                    | "requests.patch"
                    | "requests.delete"
                    | "requests.head"
                    | "requests.request"
                    | "httpx.get"
                    | "httpx.post"
                    | "httpx.put"
                    | "httpx.patch"
                    | "httpx.delete"
                    | "httpx.request"
                    | "urllib.request.urlopen"
            );
            let is_untimed_client_call = callee
                .split('.')
                .next()
                .map(|obj| untimed_clients.contains(obj) && !timed_clients.contains(obj))
                .unwrap_or(false)
                && matches!(
                    callee_method(callee),
                    "get" | "post" | "put" | "patch" | "delete" | "request"
                );
            if (is_direct_http || is_untimed_client_call) && !args_txt.contains("timeout=") {
                out.push(finding(
                    "missing-outbound-timeout",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            }

            // 2. unbounded-retry-loop (recursive self-call inside except block without bound)
            if let Some(except_node) = find_ancestor(node, &["except_clause"]) {
                if let Some(fn_def) = find_ancestor(node, &["function_definition"]) {
                    let fn_name = fn_def
                        .child_by_field_name("name")
                        .map(|n| node_text(n, src).trim())
                        .unwrap_or("");
                    if !fn_name.is_empty() && callee == fn_name {
                        let ex_txt = node_text(except_node, src);
                        if !ex_txt.contains("raise") && !ex_txt.contains("if ") {
                            out.push(finding(
                                "unbounded-retry-loop",
                                file_path,
                                &node_snippet(node, src),
                                node_line(node) as f64,
                            ));
                        }
                    }
                }
            }

            // 3. blocking-io-in-async
            let is_blocking_py = callee == "time.sleep"
                || callee.starts_with("requests.")
                || matches!(
                    callee,
                    "subprocess.run"
                        | "subprocess.call"
                        | "subprocess.check_output"
                        | "subprocess.Popen"
                        | "open"
                );
            if is_blocking_py && is_inside_async_fn(node, src, FileKind::Python) {
                // Skip open(..., ...) if preceded by `aiofiles.open`
                if !(callee == "open" && node_text(node, src).contains("aiofiles.open")) {
                    out.push(finding(
                        "blocking-io-in-async",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                }
            }

            // 4. missing-graceful-shutdown
            if !has_shutdown_signal
                && matches!(callee, "uvicorn.run" | "app.run" | "web.run_app")
            {
                let has_dev_only = args
                    .iter()
                    .any(|a| unquote_py_string(node_text(*a, src)) == "false");
                if !has_dev_only {
                    out.push(finding(
                        "missing-graceful-shutdown",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                }
            }
        }
        _ => {}
    });
}
