//! Tree-sitter parsing and shared AST helpers for TypeScript, JavaScript,
//! Python, and SQL.

use std::cell::RefCell;

use tree_sitter::{Node, Parser, Tree};

use crate::lang::FileKind;

thread_local! {
    static TS_PARSER: RefCell<Parser> = RefCell::new({
        let mut p = Parser::new();
        p.set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
            .expect("load tree-sitter-typescript");
        p
    });
    static JS_PARSER: RefCell<Parser> = RefCell::new({
        let mut p = Parser::new();
        p.set_language(&tree_sitter_javascript::LANGUAGE.into())
            .expect("load tree-sitter-javascript");
        p
    });
    static PY_PARSER: RefCell<Parser> = RefCell::new({
        let mut p = Parser::new();
        p.set_language(&tree_sitter_python::LANGUAGE.into())
            .expect("load tree-sitter-python");
        p
    });
    static SQL_PARSER: RefCell<Parser> = RefCell::new({
        let mut p = Parser::new();
        p.set_language(&tree_sitter_sequel::LANGUAGE.into())
            .expect("load tree-sitter-sequel");
        p
    });
}

/// Parse source text with the appropriate tree-sitter grammar.
pub fn parse_tree(kind: FileKind, content: &str) -> Option<Tree> {
    match kind {
        FileKind::TypeScript => TS_PARSER.with(|p| p.borrow_mut().parse(content, None)),
        FileKind::JavaScript => JS_PARSER.with(|p| p.borrow_mut().parse(content, None)),
        FileKind::Python => PY_PARSER.with(|p| p.borrow_mut().parse(content, None)),
        FileKind::Sql => SQL_PARSER.with(|p| p.borrow_mut().parse(content, None)),
        _ => None,
    }
}

/// Slice a node's UTF-8 source text.
pub fn node_text<'a>(node: Node<'_>, src: &'a str) -> &'a str {
    node.utf8_text(src.as_bytes()).unwrap_or("")
}

/// 1-based start line of a node.
pub fn node_line(node: Node<'_>) -> usize {
    node.start_position().row + 1
}

/// 1-based line number truncated snippet (single line, trimmed, max 120 chars).
pub fn line_snippet(src: &str, line: usize) -> String {
    let raw = src
        .lines()
        .nth(line.saturating_sub(1))
        .unwrap_or("")
        .trim();
    clip_snippet(raw, 120)
}

/// Compact single-line snippet of a node.
pub fn node_snippet(node: Node<'_>, src: &str) -> String {
    let raw = node_text(node, src);
    let first_line = raw.lines().next().unwrap_or("").trim();
    clip_snippet(first_line, 120)
}

pub fn clip_snippet(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{out}…")
}

/// Depth-first pre-order walk of `root`.
pub fn walk_tree<'a>(root: Node<'a>, f: &mut impl FnMut(Node<'a>)) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        f(node);
        let count = node.child_count();
        for i in (0..count).rev() {
            if let Some(child) = node.child(i) {
                stack.push(child);
            }
        }
    }
}

/// Strip surrounding quotes (`'`, `"`, `` ` ``) from a JS/TS/Python string literal.
pub fn unquote_string(raw: &str) -> &str {
    let s = raw.trim();
    if s.len() >= 2 {
        let bytes = s.as_bytes();
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'\'' && last == b'\'')
            || (first == b'"' && last == b'"')
            || (first == b'`' && last == b'`')
        {
            return &s[1..s.len() - 1];
        }
    }
    s
}

/// Strip Python string prefixes (`f`, `r`, `b`, `u`, `fr`, `rf`) and quotes.
pub fn unquote_py_string(raw: &str) -> &str {
    let mut s = raw.trim();
    while s.starts_with(['f', 'F', 'r', 'R', 'b', 'B', 'u', 'U']) && s.len() > 1 {
        let rest = &s[1..];
        if rest.starts_with(['"', '\'', 'f', 'F', 'r', 'R', 'b', 'B', 'u', 'U']) {
            s = rest;
        } else {
            break;
        }
    }
    for q in ["\"\"\"", "'''", "\"", "'"] {
        if s.len() >= q.len() * 2 && s.starts_with(q) && s.ends_with(q) {
            return &s[q.len()..s.len() - q.len()];
        }
    }
    s
}

/// Return true if `node` has any ancestor whose `kind()` is in `kinds`.
pub fn has_ancestor(node: Node<'_>, kinds: &[&str]) -> bool {
    let mut cur = node.parent();
    while let Some(p) = cur {
        if kinds.contains(&p.kind()) {
            return true;
        }
        cur = p.parent();
    }
    false
}

/// Nearest enclosing ancestor matching `kinds`.
pub fn find_ancestor<'a>(node: Node<'a>, kinds: &[&str]) -> Option<Node<'a>> {
    let mut cur = node.parent();
    while let Some(p) = cur {
        if kinds.contains(&p.kind()) {
            return Some(p);
        }
        cur = p.parent();
    }
    None
}

/// True when `node` sits inside an `async` function/arrow/method in TS/JS or Python.
pub fn is_inside_async_fn(node: Node<'_>, src: &str, kind: FileKind) -> bool {
    let mut cur = node.parent();
    while let Some(p) = cur {
        match kind {
            FileKind::TypeScript | FileKind::JavaScript => {
                if matches!(
                    p.kind(),
                    "function_declaration"
                        | "function_expression"
                        | "function"
                        | "arrow_function"
                        | "method_definition"
                ) {
                    let head = node_text(p, src);
                    let prefix = head.split(['(', '{']).next().unwrap_or("");
                    if prefix.split_whitespace().any(|w| w == "async") {
                        return true;
                    }
                    // Nested synchronous function stops async inheritance
                    return false;
                }
            }
            FileKind::Python => {
                if p.kind() == "function_definition" {
                    let head = node_text(p, src);
                    return head.trim_start().starts_with("async def ")
                        || head.trim_start().starts_with("async\tdef ");
                }
            }
            _ => {}
        }
        cur = p.parent();
    }
    false
}

/// Extract callee name of a JS/TS `call_expression` or Python `call`.
pub fn call_callee_text<'a>(call: Node<'_>, src: &'a str) -> &'a str {
    call.child_by_field_name("function")
        .map(|n| node_text(n, src).trim())
        .unwrap_or("")
}

/// Last segment of a dotted/member callee (`prisma.user.findUnique` -> `findUnique`).
pub fn callee_method(callee: &str) -> &str {
    callee
        .rsplit('.')
        .next()
        .unwrap_or(callee)
        .trim()
}

/// Positional/named argument nodes of a `call_expression` / `call`.
pub fn call_args<'a>(call: Node<'a>) -> Vec<Node<'a>> {
    let Some(args_node) = call.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for i in 0..args_node.named_child_count() {
        if let Some(ch) = args_node.named_child(i) {
            out.push(ch);
        }
    }
    out
}

/// A parsed module import reference extracted via tree-sitter AST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRef {
    pub specifier: String,
    pub line: usize,
    pub snippet: String,
    pub is_type_only: bool,
}

/// Extract all module imports from a TS/JS or Python file via AST.
pub fn extract_imports(content: &str, file_path: &str) -> Vec<ImportRef> {
    let kind = crate::lang::classify_file(file_path);
    let Some(tree) = parse_tree(kind, content) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    match kind {
        FileKind::TypeScript | FileKind::JavaScript => {
            walk_tree(tree.root_node(), &mut |node| match node.kind() {
                "import_statement" | "export_statement" => {
                    let text = node_text(node, content);
                    let is_type_only = text.trim_start().starts_with("import type ")
                        || text.trim_start().starts_with("export type ");
                    if let Some(src_node) = node.child_by_field_name("source") {
                        let spec = unquote_string(node_text(src_node, content)).to_string();
                        if !spec.is_empty() {
                            out.push(ImportRef {
                                specifier: spec,
                                line: node_line(node),
                                snippet: node_snippet(node, content),
                                is_type_only,
                            });
                        }
                    }
                }
                "call_expression" => {
                    let callee = call_callee_text(node, content);
                    if callee == "require" || callee == "import" {
                        let args = call_args(node);
                        if let Some(first) = args.first() {
                            if first.kind() == "string" {
                                let spec = unquote_string(node_text(*first, content)).to_string();
                                if !spec.is_empty() {
                                    out.push(ImportRef {
                                        specifier: spec,
                                        line: node_line(node),
                                        snippet: node_snippet(node, content),
                                        is_type_only: false,
                                    });
                                }
                            }
                        }
                    }
                }
                _ => {}
            });
        }
        FileKind::Python => {
            walk_tree(tree.root_node(), &mut |node| match node.kind() {
                "import_statement" => {
                    for i in 0..node.named_child_count() {
                        if let Some(ch) = node.named_child(i) {
                            let spec = match ch.kind() {
                                "dotted_name" => node_text(ch, content).trim().to_string(),
                                "aliased_import" => ch
                                    .child_by_field_name("name")
                                    .map(|n| node_text(n, content).trim().to_string())
                                    .unwrap_or_default(),
                                _ => String::new(),
                            };
                            if !spec.is_empty() {
                                out.push(ImportRef {
                                    specifier: spec,
                                    line: node_line(node),
                                    snippet: node_snippet(node, content),
                                    is_type_only: false,
                                });
                            }
                        }
                    }
                }
                "import_from_statement" => {
                    if let Some(mod_node) = node.child_by_field_name("module_name") {
                        let spec = node_text(mod_node, content).trim().to_string();
                        if !spec.is_empty() {
                            out.push(ImportRef {
                                specifier: spec,
                                line: node_line(node),
                                snippet: node_snippet(node, content),
                                is_type_only: false,
                            });
                        }
                    }
                }
                _ => {}
            });
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_four_grammars_and_extracts_imports() {
        let ts = "import type { Order } from '../domain/order';\nimport { db } from '../infrastructure/db';\n";
        let imports = extract_imports(ts, "a.ts");
        assert_eq!(imports.len(), 2);
        assert!(imports[0].is_type_only);
        assert_eq!(imports[0].specifier, "../domain/order");
        assert!(!imports[1].is_type_only);
        assert_eq!(imports[1].specifier, "../infrastructure/db");

        let py = "from .repo import Repo\nimport app.transport.routes as r\n";
        let py_imports = extract_imports(py, "a.py");
        assert_eq!(py_imports.len(), 2);
        assert_eq!(py_imports[0].specifier, ".repo");
        assert_eq!(py_imports[1].specifier, "app.transport.routes");

        assert!(parse_tree(FileKind::Sql, "SELECT id FROM users LIMIT 10;").is_some());
    }
}
