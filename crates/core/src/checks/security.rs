//! Security scope checks (`security`):
//! 1. `raw-sql-interpolation`
//! 2. `hardcoded-secret`
//! 3. `jwt-unverified-decode`
//! 4. `tls-verify-disabled`
//! 5. `permissive-cors-credentials`
//! 6. `missing-rate-limit-public`
//! 7. `mass-assignment-unguarded`

use std::collections::HashMap;

use once_cell::sync::Lazy;
use platypus_foundation::findings::{finding, Finding};
use regex::Regex;
use tree_sitter::{Node, Tree};

use crate::ast::{
    call_args, call_callee_text, callee_method, clip_snippet, find_ancestor, line_snippet,
    node_line, node_snippet, node_text, unquote_py_string, unquote_string, walk_tree,
};
use crate::checks::contracts::{
    is_auth_or_public_route, parse_dockerfile, parse_env, parse_openapi,
};
use crate::lang::FileKind;

static SQL_VERB_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^\s*(?:SELECT|INSERT|UPDATE|DELETE|CREATE|ALTER|DROP|TRUNCATE|WITH|MERGE|REPLACE)\b")
        .unwrap()
});

static KNOWN_TOKEN_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?:sk_live_[0-9a-zA-Z]{16,}|rk_live_[0-9a-zA-Z]{16,}|ghp_[0-9a-zA-Z]{20,}|gho_[0-9a-zA-Z]{20,}|github_pat_[0-9a-zA-Z_]{20,}|AKIA[0-9A-Z]{16}|xox[baprs]-[0-9a-zA-Z-]{16,}|-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----)",
    )
    .unwrap()
});

static DB_URL_CRED_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:postgres(?:ql)?|mysql|mongodb(?:\+srv)?|redis|amqp)://[^:/\s]+:([^@\s]+)@")
        .unwrap()
});

static SECRET_NAME_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)(?:^|_)(?:secret|password|passwd|api_?key|api_?secret|private_?key|signing_?key|signing_?secret|auth_?token|access_?token|bot_?token|client_?secret|jwt_?secret|encryption_?key|master_?key|webhook_?secret)(?:$|_)|(?:Secret|Password|ApiKey|ApiSecret|PrivateKey|SigningKey|AuthToken|AccessToken|BotToken|ClientSecret|JwtSecret)$",
    )
    .unwrap()
});

fn is_placeholder_value(val: &str) -> bool {
    let trimmed = val.trim();
    if trimmed.is_empty() || trimmed.len() < 8 {
        return true;
    }
    if trimmed.starts_with("${") || trimmed.starts_with('$') || trimmed.starts_with('<') {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if [
        "changeme",
        "change_me",
        "replace_me",
        "your_",
        "your-",
        "example",
        "dummy",
        "placeholder",
        "todo",
        "fixme",
        "sample",
        "test_",
        "test-",
        "fake",
        "mock",
        "_here",
    ]
    .iter()
    .any(|p| lower.contains(p))
    {
        return true;
    }
    // Common HTTP header names or token types (e.g. "x-auth-token", "Bearer")
    if lower.starts_with("x-") || lower == "bearer" || lower == "password" || lower == "secret" {
        return true;
    }
    // Repeated single character like "xxxxxxxx"
    let first = lower.chars().next().unwrap_or(' ');
    if lower.chars().all(|c| c == first) {
        return true;
    }
    false
}

fn is_hardcoded_secret_assignment(name: &str, value: &str) -> bool {
    if KNOWN_TOKEN_RE.is_match(value) {
        return true;
    }
    if let Some(caps) = DB_URL_CRED_RE.captures(value) {
        let pass = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        if !is_placeholder_value(pass) {
            return true;
        }
    }
    if SECRET_NAME_RE.is_match(name) && !is_placeholder_value(value) {
        return true;
    }
    false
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
        FileKind::EnvFile => check_env(content, file_path, &mut out),
        FileKind::OpenApi => check_openapi(content, file_path, &mut out),
        _ => {}
    }
    out
}

fn is_sql_exec_method(callee: &str) -> bool {
    let method = callee_method(callee);
    // `$queryRaw` / `$executeRaw` are Prisma's safe tagged template methods unless called as functions,
    // while `$queryRawUnsafe` / `$executeRawUnsafe` are always unsafe.
    matches!(
        method,
        "query"
            | "execute"
            | "exec"
            | "raw"
            | "$queryRawUnsafe"
            | "$executeRawUnsafe"
            | "executeRaw"
            | "queryRaw"
    )
}

fn expr_is_interpolated_sql(node: Node<'_>, src: &str) -> bool {
    match node.kind() {
        "template_string" => {
            let text = unquote_string(node_text(node, src));
            let has_sub = (0..node.named_child_count())
                .filter_map(|i| node.named_child(i))
                .any(|c| c.kind() == "template_substitution");
            has_sub && SQL_VERB_RE.is_match(text)
        }
        "binary_expression" => {
            let text = node_text(node, src);
            let op = node
                .child_by_field_name("operator")
                .map(|n| node_text(n, src))
                .unwrap_or("");
            op == "+" && (text.contains('\'') || text.contains('"') || text.contains('`'))
                && (SQL_VERB_RE.is_match(unquote_string(text))
                    || text.to_ascii_uppercase().contains("SELECT ")
                    || text.to_ascii_uppercase().contains("DELETE ")
                    || text.to_ascii_uppercase().contains("UPDATE ")
                    || text.to_ascii_uppercase().contains("INSERT "))
        }
        _ => false,
    }
}

fn check_js_ts(root: Node<'_>, src: &str, file_path: &str, out: &mut Vec<Finding>) {
    // Track local variables assigned an interpolated SQL string in the file so `db.execute(sql)` flags.
    let mut dynamic_sql_vars: HashMap<String, usize> = HashMap::new();
    let mut protected_routers: Vec<String> = Vec::new();

    walk_tree(root, &mut |node| {
        match node.kind() {
            "variable_declarator" => {
                if let (Some(name_n), Some(val_n)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("value"),
                ) {
                    let name = node_text(name_n, src).trim();
                    if val_n.kind() == "string" || val_n.kind() == "template_string" {
                        let raw_val = unquote_string(node_text(val_n, src));
                        if is_hardcoded_secret_assignment(name, raw_val) {
                            out.push(finding(
                                "hardcoded-secret",
                                file_path,
                                &node_snippet(node, src),
                                node_line(val_n) as f64,
                            ));
                        }
                    }
                    if expr_is_interpolated_sql(val_n, src) {
                        dynamic_sql_vars.insert(name.to_string(), node_line(node));
                    }
                }
            }
            "assignment_expression" => {
                if let (Some(left), Some(right)) = (
                    node.child_by_field_name("left"),
                    node.child_by_field_name("right"),
                ) {
                    let left_txt = node_text(left, src).trim();
                    if left_txt.contains("NODE_TLS_REJECT_UNAUTHORIZED") {
                        let r_val = unquote_string(node_text(right, src));
                        if r_val == "0" || r_val.eq_ignore_ascii_case("false") {
                            out.push(finding(
                                "tls-verify-disabled",
                                file_path,
                                &node_snippet(node, src),
                                node_line(node) as f64,
                            ));
                        }
                    } else if right.kind() == "string" || right.kind() == "template_string" {
                        let prop = left_txt.rsplit('.').next().unwrap_or(left_txt);
                        let raw_val = unquote_string(node_text(right, src));
                        if is_hardcoded_secret_assignment(prop, raw_val) {
                            out.push(finding(
                                "hardcoded-secret",
                                file_path,
                                &node_snippet(node, src),
                                node_line(node) as f64,
                            ));
                        }
                    }
                }
            }
            "pair" => {
                if let (Some(k), Some(v)) = (
                    node.child_by_field_name("key"),
                    node.child_by_field_name("value"),
                ) {
                    let key_txt = unquote_string(node_text(k, src).trim());
                    let val_txt = node_text(v, src).trim();
                    if key_txt == "rejectUnauthorized" && val_txt == "false" {
                        out.push(finding(
                            "tls-verify-disabled",
                            file_path,
                            &node_snippet(node, src),
                            node_line(node) as f64,
                        ));
                    } else if v.kind() == "string" || v.kind() == "template_string" {
                        let raw_val = unquote_string(val_txt);
                        if is_hardcoded_secret_assignment(key_txt, raw_val) {
                            out.push(finding(
                                "hardcoded-secret",
                                file_path,
                                &node_snippet(node, src),
                                node_line(node) as f64,
                            ));
                        }
                    }
                }
            }
            "object" => {
                // permissive-cors-credentials in config objects
                let mut origin_line: Option<usize> = None;
                let mut has_wildcard_or_true_origin = false;
                let mut has_credentials_true = false;
                for i in 0..node.named_child_count() {
                    if let Some(ch) = node.named_child(i) {
                        if ch.kind() == "pair" {
                            if let (Some(k), Some(v)) = (
                                ch.child_by_field_name("key"),
                                ch.child_by_field_name("value"),
                            ) {
                                let k_txt = unquote_string(node_text(k, src).trim());
                                let v_txt = node_text(v, src).trim();
                                let v_unq = unquote_string(v_txt);
                                if k_txt == "origin" && (v_unq == "*" || v_txt == "true") {
                                    has_wildcard_or_true_origin = true;
                                    origin_line = Some(node_line(ch));
                                }
                                if k_txt == "credentials" && v_txt == "true" {
                                    has_credentials_true = true;
                                }
                            }
                        }
                    }
                }
                if has_wildcard_or_true_origin && has_credentials_true {
                    if let Some(line) = origin_line {
                        out.push(finding(
                            "permissive-cors-credentials",
                            file_path,
                            &line_snippet(src, line),
                            line as f64,
                        ));
                    }
                }
            }
            "function_declaration"
            | "function_expression"
            | "arrow_function"
            | "method_definition" => {
                // Header-based CORS reflection without allowlist check in the handler
                let fn_txt = node_text(node, src);
                let lower = fn_txt.to_ascii_lowercase();
                let has_allowlist_guard = lower.contains("allowlist")
                    || lower.contains("allowed")
                    || lower.contains("whitelist")
                    || lower.contains(".includes(")
                    || lower.contains(".has(");
                if lower.contains("access-control-allow-credentials")
                    && lower.contains("access-control-allow-origin")
                    && (lower.contains("req.headers.origin")
                        || lower.contains("'*'")
                        || lower.contains("\"*\""))
                    && !has_allowlist_guard
                {
                    walk_tree(node, &mut |stmt| {
                        if stmt.kind() == "call_expression" {
                            let s_txt = node_text(stmt, src);
                            if s_txt.contains("Access-Control-Allow-Origin")
                                && (s_txt.contains("req.headers.origin")
                                    || s_txt.contains("'*'")
                                    || s_txt.contains("\"*\""))
                            {
                                out.push(finding(
                                    "permissive-cors-credentials",
                                    file_path,
                                    &node_snippet(stmt, src),
                                    node_line(stmt) as f64,
                                ));
                            }
                        }
                    });
                }
            }
            "call_expression" => {
                let callee = call_callee_text(node, src);
                let method = callee_method(callee);
                let args = call_args(node);

                // 1. raw-sql-interpolation
                if is_sql_exec_method(callee) {
                    for arg in &args {
                        let flagged = if expr_is_interpolated_sql(*arg, src) {
                            true
                        } else if arg.kind() == "identifier" {
                            dynamic_sql_vars.contains_key(node_text(*arg, src).trim())
                        } else {
                            false
                        };
                        if flagged {
                            out.push(finding(
                                "raw-sql-interpolation",
                                file_path,
                                &node_snippet(node, src),
                                node_line(node) as f64,
                            ));
                            break;
                        }
                    }
                }

                // 2. jwt-unverified-decode
                if callee == "decodeJwt"
                    || callee == "jwt.decode"
                    || callee.ends_with(".jwt.decode")
                {
                    out.push(finding(
                        "jwt-unverified-decode",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                } else if callee == "jwt.verify" || callee.ends_with(".jwt.verify") {
                    let call_txt = node_text(node, src);
                    if call_txt.contains("'none'") || call_txt.contains("\"none\"") {
                        out.push(finding(
                            "jwt-unverified-decode",
                            file_path,
                            &node_snippet(node, src),
                            node_line(node) as f64,
                        ));
                    }
                }

                // 3. missing-rate-limit-public
                if method == "use" {
                    let obj = callee.rsplit_once('.').map(|(o, _)| o).unwrap_or("");
                    let args_txt: String = args.iter().map(|a| node_text(*a, src)).collect::<Vec<_>>().join(" ");
                    let lower = args_txt.to_ascii_lowercase();
                    if lower.contains("limiter")
                        || lower.contains("ratelimit")
                        || lower.contains("throttle")
                        || lower.contains("slowdown")
                    {
                        protected_routers.push(obj.to_string());
                    }
                } else if matches!(method, "get" | "post" | "put" | "patch" | "delete" | "all")
                {
                    if let Some(first) = args.first() {
                        if first.kind() == "string" {
                            let route = unquote_string(node_text(*first, src));
                            if is_auth_or_public_route(route) {
                                let obj = callee.rsplit_once('.').map(|(o, _)| o).unwrap_or("");
                                let has_mw = args.iter().skip(1).any(|a| {
                                    let t = node_text(*a, src).to_ascii_lowercase();
                                    t.contains("limiter")
                                        || t.contains("ratelimit")
                                        || t.contains("rate_limit")
                                        || t.contains("throttle")
                                        || t.contains("slowdown")
                                });
                                if !has_mw && !protected_routers.iter().any(|r| r == obj) {
                                    out.push(finding(
                                        "missing-rate-limit-public",
                                        file_path,
                                        &node_snippet(node, src),
                                        node_line(node) as f64,
                                    ));
                                }
                            }
                        }
                    }
                }

                // 4. mass-assignment-unguarded
                if matches!(
                    method,
                    "create" | "createMany" | "update" | "updateMany" | "upsert" | "insert" | "save"
                ) || callee == "Object.assign"
                {
                    let args_txt: String = args
                        .iter()
                        .map(|a| node_text(*a, src))
                        .collect::<Vec<_>>()
                        .join(" ");
                    if is_raw_request_body_expr(&args_txt) {
                        out.push(finding(
                            "mass-assignment-unguarded",
                            file_path,
                            &node_snippet(node, src),
                            node_line(node) as f64,
                        ));
                    }
                }
            }
            "string" => {
                // Catch standalone token prefixes (e.g., PEM keys inside any string literal)
                // when not already matched by declarator/assignment/pair.
                let val = unquote_string(node_text(node, src));
                if KNOWN_TOKEN_RE.is_match(val)
                    && !find_ancestor(node, &["variable_declarator", "assignment_expression", "pair"]).is_some()
                {
                    out.push(finding(
                        "hardcoded-secret",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                }
            }
            _ => {}
        }
    });
}

fn is_raw_request_body_expr(args_txt: &str) -> bool {
    let has_raw = args_txt.contains("req.body") || args_txt.contains("request.body");
    if !has_raw {
        return false;
    }
    // Check if it's passing req.body directly (`create(req.body)`, `data: req.body`, `...req.body`, `Object.assign(x, req.body)`)
    // rather than picking individual fields (`req.body.email`).
    let stripped = args_txt
        .replace("req.body.", "")
        .replace("request.body.", "");
    stripped.contains("req.body") || stripped.contains("request.body")
}

fn py_expr_is_interpolated_sql(node: Node<'_>, src: &str) -> bool {
    match node.kind() {
        "string" => {
            let has_interp = (0..node.named_child_count())
                .filter_map(|i| node.named_child(i))
                .any(|c| c.kind() == "interpolation");
            let text = unquote_py_string(node_text(node, src));
            has_interp && SQL_VERB_RE.is_match(text)
        }
        "binary_operator" => {
            let text = node_text(node, src);
            (text.contains('%') || text.contains('+'))
                && (SQL_VERB_RE.is_match(unquote_py_string(text))
                    || text.to_ascii_uppercase().contains("SELECT ")
                    || text.to_ascii_uppercase().contains("DELETE ")
                    || text.to_ascii_uppercase().contains("UPDATE ")
                    || text.to_ascii_uppercase().contains("INSERT "))
        }
        "call" => {
            let callee = call_callee_text(node, src);
            callee.ends_with(".format") && {
                let text = node_text(node, src);
                text.to_ascii_uppercase().contains("SELECT ")
                    || text.to_ascii_uppercase().contains("DELETE ")
                    || text.to_ascii_uppercase().contains("UPDATE ")
                    || text.to_ascii_uppercase().contains("INSERT ")
            }
        }
        _ => false,
    }
}

fn check_python(root: Node<'_>, src: &str, file_path: &str, out: &mut Vec<Finding>) {
    let mut dynamic_sql_vars: HashMap<String, usize> = HashMap::new();

    walk_tree(root, &mut |node| match node.kind() {
        "assignment" => {
            if let (Some(left), Some(right)) = (
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
            ) {
                let name = node_text(left, src).trim();
                if right.kind() == "string" {
                    let raw = unquote_py_string(node_text(right, src));
                    if is_hardcoded_secret_assignment(name, raw) {
                        out.push(finding(
                            "hardcoded-secret",
                            file_path,
                            &node_snippet(node, src),
                            node_line(node) as f64,
                        ));
                    }
                }
                if py_expr_is_interpolated_sql(right, src) {
                    dynamic_sql_vars.insert(name.to_string(), node_line(node));
                }
            }
        }
        "decorated_definition" => {
            let text = node_text(node, src);
            let mut route_line: Option<usize> = None;
            let mut has_rate_limit = false;
            for i in 0..node.named_child_count() {
                if let Some(ch) = node.named_child(i) {
                    if ch.kind() == "decorator" {
                        let d_txt = node_text(ch, src).split('#').next().unwrap_or("");
                        let d_lower = d_txt.to_ascii_lowercase();
                        if d_lower.contains("limiter")
                            || d_lower.contains("ratelimit")
                            || d_lower.contains("rate_limit")
                            || d_lower.contains("throttle")
                        {
                            has_rate_limit = true;
                        }
                        if (d_lower.contains(".post(")
                            || d_lower.contains(".get(")
                            || d_lower.contains(".put(")
                            || d_lower.contains(".route("))
                            && is_auth_or_public_route(d_txt)
                        {
                            route_line = Some(node_line(ch));
                        }
                    }
                }
            }
            if let Some(line) = route_line {
                let code_lower: String = text
                    .lines()
                    .map(|l| l.split('#').next().unwrap_or(""))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_ascii_lowercase();
                if !has_rate_limit
                    && !code_lower.contains("ratelimit")
                    && !code_lower.contains("rate_limit")
                    && !code_lower.contains("limiter")
                {
                    out.push(finding(
                        "missing-rate-limit-public",
                        file_path,
                        &line_snippet(src, line),
                        line as f64,
                    ));
                }
            }
        }
        "call" => {
            let callee = call_callee_text(node, src);
            let method = callee_method(callee);
            let args = call_args(node);

            // 1. raw-sql-interpolation
            if matches!(method, "execute" | "executemany" | "exec" | "raw") {
                for arg in &args {
                    let flagged = if py_expr_is_interpolated_sql(*arg, src) {
                        true
                    } else if arg.kind() == "identifier" {
                        dynamic_sql_vars.contains_key(node_text(*arg, src).trim())
                    } else {
                        false
                    };
                    if flagged {
                        out.push(finding(
                            "raw-sql-interpolation",
                            file_path,
                            &node_snippet(node, src),
                            node_line(node) as f64,
                        ));
                        break;
                    }
                }
            }

            // 2. jwt-unverified-decode
            if callee == "jwt.decode" || callee.ends_with(".jwt.decode") {
                let call_txt = node_text(node, src);
                let normalized: String = call_txt.chars().filter(|c| !c.is_whitespace()).collect();
                if normalized.contains("\"verify_signature\":False")
                    || normalized.contains("'verify_signature':False")
                    || normalized.contains("verify=False")
                    || normalized.contains("algorithms=[\"none\"]")
                    || normalized.contains("algorithms=['none']")
                {
                    out.push(finding(
                        "jwt-unverified-decode",
                        file_path,
                        &node_snippet(node, src),
                        node_line(node) as f64,
                    ));
                }
            }

            // 3. tls-verify-disabled
            if callee == "ssl._create_unverified_context" {
                out.push(finding(
                    "tls-verify-disabled",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            } else if args.iter().any(|a| {
                a.kind() == "keyword_argument"
                    && a.child_by_field_name("name")
                        .map(|n| node_text(n, src).trim() == "verify")
                        .unwrap_or(false)
                    && a.child_by_field_name("value")
                        .map(|v| node_text(v, src).trim() == "False")
                        .unwrap_or(false)
            }) && !callee.ends_with("jwt.decode")
            {
                out.push(finding(
                    "tls-verify-disabled",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            }

            // 4. permissive-cors-credentials
            if callee == "CORSMiddleware" || callee.ends_with(".add_middleware") || method == "CORS"
            {
                let mut wildcard_line: Option<usize> = None;
                let mut creds_true = false;
                for arg in &args {
                    if arg.kind() == "keyword_argument" {
                        let name = arg
                            .child_by_field_name("name")
                            .map(|n| node_text(n, src).trim())
                            .unwrap_or("");
                        let val = arg
                            .child_by_field_name("value")
                            .map(|v| node_text(v, src).trim())
                            .unwrap_or("");
                        if (name == "allow_origins" || name == "origins")
                            && (val.contains("\"*\"") || val.contains("'*'"))
                        {
                            wildcard_line = Some(node_line(*arg));
                        }
                        if (name == "allow_credentials" || name == "supports_credentials")
                            && val == "True"
                        {
                            creds_true = true;
                        }
                    }
                }
                if creds_true {
                    if let Some(line) = wildcard_line {
                        out.push(finding(
                            "permissive-cors-credentials",
                            file_path,
                            &line_snippet(src, line),
                            line as f64,
                        ));
                    }
                }
            }

            // 5. mass-assignment-unguarded
            let call_txt = node_text(node, src);
            if call_txt.contains("**")
                && (call_txt.contains("request.json")
                    || call_txt.contains("request.data")
                    || call_txt.contains("request.form"))
            {
                out.push(finding(
                    "mass-assignment-unguarded",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            } else if callee == "setattr" && args.len() >= 3 {
                if let Some(loop_node) = find_ancestor(node, &["for_statement"]) {
                    let loop_txt = node_text(loop_node, src);
                    if loop_txt.contains("request.data")
                        || loop_txt.contains("request.json")
                        || loop_txt.contains("request.form")
                    {
                        out.push(finding(
                            "mass-assignment-unguarded",
                            file_path,
                            &node_snippet(node, src),
                            node_line(node) as f64,
                        ));
                    }
                }
            }
        }
        _ => {}
    });
}

fn check_dockerfile(content: &str, file_path: &str, out: &mut Vec<Finding>) {
    for entry in parse_dockerfile(content) {
        if entry.instruction == "ENV" || entry.instruction == "ARG" {
            for token in entry.rest.split_whitespace() {
                if let Some((k, v)) = token.split_once('=') {
                    let clean_v = unquote_string(v);
                    if k.eq_ignore_ascii_case("NODE_TLS_REJECT_UNAUTHORIZED") && clean_v == "0" {
                        out.push(finding(
                            "tls-verify-disabled",
                            file_path,
                            &clip_snippet(&entry.snippet, 120),
                            entry.line as f64,
                        ));
                    } else if is_hardcoded_secret_assignment(k, clean_v) {
                        out.push(finding(
                            "hardcoded-secret",
                            file_path,
                            &clip_snippet(&entry.snippet, 120),
                            entry.line as f64,
                        ));
                    }
                }
            }
        } else if entry.instruction == "RUN" {
            let lower = entry.rest.to_ascii_lowercase();
            let curl_insecure = lower.contains("curl ")
                && (lower.contains(" -k ")
                    || lower.contains(" --insecure")
                    || lower.ends_with(" -k"));
            let wget_insecure = lower.contains("wget ") && lower.contains("--no-check-certificate");
            if curl_insecure || wget_insecure {
                out.push(finding(
                    "tls-verify-disabled",
                    file_path,
                    &clip_snippet(&entry.snippet, 120),
                    entry.line as f64,
                ));
            }
        }
    }
}

fn check_env(content: &str, file_path: &str, out: &mut Vec<Finding>) {
    for entry in parse_env(content) {
        if (entry.key.eq_ignore_ascii_case("NODE_TLS_REJECT_UNAUTHORIZED")
            || entry.key.eq_ignore_ascii_case("PYTHONHTTPSVERIFY"))
            && entry.value.trim() == "0"
        {
            out.push(finding(
                "tls-verify-disabled",
                file_path,
                &clip_snippet(&entry.snippet, 120),
                entry.line as f64,
            ));
        } else if is_hardcoded_secret_assignment(&entry.key, &entry.value) {
            out.push(finding(
                "hardcoded-secret",
                file_path,
                &clip_snippet(&entry.snippet, 120),
                entry.line as f64,
            ));
        }
    }
}

fn check_openapi(content: &str, file_path: &str, out: &mut Vec<Finding>) {
    let spec = parse_openapi(content);
    for op in spec.operations {
        if is_auth_or_public_route(&op.path) && !op.has_rate_limit {
            out.push(finding(
                "missing-rate-limit-public",
                file_path,
                &op.snippet,
                op.line as f64,
            ));
        }
    }
    for (idx, raw) in content.lines().enumerate() {
        if KNOWN_TOKEN_RE.is_match(raw) {
            out.push(finding(
                "hardcoded-secret",
                file_path,
                &clip_snippet(raw, 120),
                (idx + 1) as f64,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::check;
    use crate::ast::parse_tree;
    use crate::lang::FileKind;

    #[test]
    fn detects_provider_token_prefixes_without_literal_fixtures() {
        let token = ["sk_live", "_51TestFixtureToken99887766"].concat();
        let src = format!("export const k = \"{token}\";\n");
        let tree = parse_tree(FileKind::TypeScript, &src);
        let findings = check(FileKind::TypeScript, &src, "src/cfg.ts", tree.as_ref());
        assert!(
            findings.iter().any(|f| f.antipattern == "hardcoded-secret"),
            "{findings:?}"
        );
    }
}
