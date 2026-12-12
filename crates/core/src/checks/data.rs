//! Data & schema scope checks (`data`):
//! 14. `unsafe-destructive-migration`
//! 15. `float-monetary-column`
//! 16. `query-in-loop`
//! 17. `unbounded-select`
//! 18. `unindexed-foreign-key`
//! 19. `transaction-external-io`

use std::collections::{HashMap, HashSet};

use once_cell::sync::Lazy;
use platypus_foundation::findings::{finding, Finding};
use regex::Regex;
use tree_sitter::{Node, Tree};

use crate::ast::{
    call_args, call_callee_text, callee_method, clip_snippet, find_ancestor, has_ancestor,
    node_line, node_snippet, node_text, unquote_py_string, walk_tree,
};
use crate::checks::contracts::parse_prisma;
use crate::lang::FileKind;

static MONETARY_NAME_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)(?:^|_)(?:price|amount|balance|cost|total|fee|fees|tax|salary|revenue|subtotal|discount|refund|wage|payment)(?:$|_|cents|usd|eur|gbp)|(?:Price|Amount|Balance|Cost|Total|Fee|Tax|Salary|Revenue|Subtotal|Discount|Refund|Wage)$",
    )
    .unwrap()
});

static NON_MONETARY_QUALIFIER_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(?:_rate|_ratio|_pct|_percent|discount_rate|tax_rate|weight|lat|lon|score|count|qty|quantity)$")
        .unwrap()
});

fn is_monetary_field_name(name: &str) -> bool {
    if NON_MONETARY_QUALIFIER_RE.is_match(name) {
        return false;
    }
    if MONETARY_NAME_RE.is_match(name) {
        return true;
    }
    // Check camelCase tokens like `totalPrice`, `shippingFee`, `unitCost`
    let lower = name.to_ascii_lowercase();
    if lower.contains("rate") || lower.contains("ratio") || lower.contains("percent") {
        return false;
    }
    [
        "price", "amount", "balance", "cost", "fee", "salary", "revenue", "subtotal", "refund",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

pub fn check(
    kind: FileKind,
    content: &str,
    file_path: &str,
    tree: Option<&Tree>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    match kind {
        FileKind::Sql => check_sql(content, file_path, tree, &mut out),
        FileKind::Prisma => check_prisma(content, file_path, &mut out),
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
        _ => {}
    }
    out
}

// ─── SQL checks ──────────────────────────────────────────────────────────────

struct SqlStmt {
    text: String,
    start_line: usize,
    lines: Vec<(usize, String)>,
}

fn split_sql_statements(content: &str) -> Vec<SqlStmt> {
    let mut stmts = Vec::new();
    let mut cur_text = String::new();
    let mut cur_lines: Vec<(usize, String)> = Vec::new();
    let mut start_line: Option<usize> = None;

    for (idx, raw) in content.lines().enumerate() {
        let line_no = idx + 1;
        // Strip single-line `-- ...` comments while preserving line mapping
        let code = strip_sql_line_comment(raw);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if start_line.is_none() {
            start_line = Some(line_no);
        }
        cur_lines.push((line_no, code.to_string()));
        if !cur_text.is_empty() {
            cur_text.push(' ');
        }
        cur_text.push_str(trimmed);

        if trimmed.ends_with(';') {
            stmts.push(SqlStmt {
                text: cur_text.trim_end_matches(';').trim().to_string(),
                start_line: start_line.unwrap_or(line_no),
                lines: std::mem::take(&mut cur_lines),
            });
            cur_text.clear();
            start_line = None;
        }
    }
    if !cur_text.trim().is_empty() {
        stmts.push(SqlStmt {
            text: cur_text.trim().to_string(),
            start_line: start_line.unwrap_or(1),
            lines: cur_lines,
        });
    }
    stmts
}

fn strip_sql_line_comment(raw: &str) -> &str {
    let mut in_single = false;
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            in_single = !in_single;
        } else if !in_single && bytes[i] == b'-' && bytes.get(i + 1) == Some(&b'-') {
            return &raw[..i];
        }
        i += 1;
    }
    raw
}

static CREATE_INDEX_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r#"(?i)^CREATE\s+(?:UNIQUE\s+)?INDEX\s+(?:CONCURRENTLY\s+)?(?:IF\s+NOT\s+EXISTS\s+)?\S+\s+ON\s+(?:ONLY\s+)?([A-Za-z_][A-Za-z0-9_."]*)\s*(?:USING\s+\w+\s*)?\(([^)]+)\)"#,
    )
    .unwrap()
});

static CREATE_TABLE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)^CREATE\s+(?:TEMP\s+|TEMPORARY\s+|UNLOGGED\s+)?TABLE\s+(?:IF\s+NOT\s+EXISTS\s+)?([A-Za-z_][A-Za-z0-9_."]*)"#)
        .unwrap()
});

static DROP_OR_TRUNCATE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:DROP\s+(?:TABLE|COLUMN|SCHEMA|DATABASE)|TRUNCATE\s+)").unwrap()
});

static ALTER_DESTRUCTIVE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^ALTER\s+TABLE\s+\S+\s+(?:DROP\s+COLUMN|ALTER\s+COLUMN\s+\S+\s+(?:SET\s+DATA\s+)?TYPE)").unwrap()
});

static ALTER_ADD_NOT_NULL_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^ALTER\s+TABLE\s+\S+\s+ADD\s+(?:COLUMN\s+)?.*\bNOT\s+NULL\b").unwrap()
});

static FLOAT_TYPE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:FLOAT|FLOAT4|FLOAT8|DOUBLE(?:\s+PRECISION)?|REAL)\b").unwrap()
});

static FK_INLINE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^\s*([A-Za-z_][A-Za-z0-9_]*)\s+.+\bREFERENCES\s+").unwrap()
});

static FK_CONSTRAINT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\bFOREIGN\s+KEY\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)\s*\)").unwrap()
});

static AGGREGATE_SELECT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^SELECT\s+(?:DISTINCT\s+)?(?:COUNT|SUM|AVG|MIN|MAX)\s*\(").unwrap()
});

static PK_LOOKUP_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\bWHERE\s+(?:\w+\.)?id\s*=\s*(?:\$\d+|:[a-zA-Z_]\w*|\?|'[^']*'|\d+)\s*$")
        .unwrap()
});

fn normalize_table_name(raw: &str) -> String {
    raw.trim_matches('"')
        .rsplit('.')
        .next()
        .unwrap_or(raw)
        .to_ascii_lowercase()
}

fn check_sql(content: &str, file_path: &str, _tree: Option<&Tree>, out: &mut Vec<Finding>) {
    let stmts = split_sql_statements(content);

    // Pre-collect all indexed (table -> leading column) across this SQL file for `unindexed-foreign-key`
    let mut indexed_cols: HashMap<String, HashSet<String>> = HashMap::new();
    for stmt in &stmts {
        if let Some(cap) = CREATE_INDEX_RE.captures(&stmt.text) {
            let tbl = normalize_table_name(&cap[1]);
            let first_col = cap[2]
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .trim_matches('"')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if !first_col.is_empty() {
                indexed_cols.entry(tbl).or_default().insert(first_col);
            }
        }
    }

    for stmt in &stmts {
        let upper = stmt.text.to_ascii_uppercase();

        // 1. unsafe-destructive-migration
        let is_destructive = DROP_OR_TRUNCATE_RE.is_match(&stmt.text)
            || ALTER_DESTRUCTIVE_RE.is_match(&stmt.text)
            || (ALTER_ADD_NOT_NULL_RE.is_match(&stmt.text) && !upper.contains("DEFAULT "))
            || (upper.starts_with("CREATE INDEX ") || upper.starts_with("CREATE UNIQUE INDEX "))
                && !upper.contains("CONCURRENTLY");

        if is_destructive {
            out.push(finding(
                "unsafe-destructive-migration",
                file_path,
                &clip_snippet(&stmt.text, 120),
                stmt.start_line as f64,
            ));
        }

        // 2. unbounded-select
        if upper.starts_with("SELECT ") && upper.contains(" FROM ") {
            let bounded = upper.contains(" LIMIT ")
                || upper.contains(" FETCH FIRST ")
                || upper.contains(" FETCH NEXT ")
                || upper.starts_with("SELECT TOP ");
            let is_agg = AGGREGATE_SELECT_RE.is_match(&stmt.text);
            let is_pk = PK_LOOKUP_RE.is_match(&stmt.text) && !upper.contains(" JOIN ");
            if !bounded && !is_agg && !is_pk {
                out.push(finding(
                    "unbounded-select",
                    file_path,
                    &clip_snippet(&stmt.text, 120),
                    stmt.start_line as f64,
                ));
            }
        }

        // 3. float-monetary-column & unindexed-foreign-key inside CREATE TABLE / ALTER TABLE ADD
        if let Some(tbl_cap) = CREATE_TABLE_RE.captures(&stmt.text) {
            let tbl = normalize_table_name(&tbl_cap[1]);
            let tbl_indexes = indexed_cols.get(&tbl);
            for (line_no, line_code) in &stmt.lines {
                let clean = line_code.trim().trim_end_matches(',');
                // Skip header/closing lines
                let clean_upper = clean.to_ascii_uppercase();
                if clean_upper.starts_with("CREATE ") || clean == ")" || clean == ");" {
                    continue;
                }
                // Check column name + float type
                let first_tok = clean.split_whitespace().next().unwrap_or("").trim_matches('"');
                if !first_tok.is_empty()
                    && !matches!(
                        first_tok.to_ascii_uppercase().as_str(),
                        "CONSTRAINT" | "PRIMARY" | "FOREIGN" | "UNIQUE" | "CHECK" | "INDEX"
                    )
                    && is_monetary_field_name(first_tok)
                    && FLOAT_TYPE_RE.is_match(clean)
                {
                    out.push(finding(
                        "float-monetary-column",
                        file_path,
                        &clip_snippet(clean, 120),
                        *line_no as f64,
                    ));
                }

                // Check inline REFERENCES or table-level FOREIGN KEY (col)
                let fk_col = if let Some(cap) = FK_INLINE_RE.captures(clean) {
                    if clean_upper.contains("UNIQUE") || clean_upper.contains("PRIMARY KEY") {
                        None
                    } else {
                        Some(cap[1].trim_matches('"').to_ascii_lowercase())
                    }
                } else if let Some(cap) = FK_CONSTRAINT_RE.captures(clean) {
                    Some(cap[1].trim_matches('"').to_ascii_lowercase())
                } else {
                    None
                };
                if let Some(col) = fk_col {
                    let has_idx = tbl_indexes.map(|s| s.contains(&col)).unwrap_or(false);
                    if !has_idx {
                        out.push(finding(
                            "unindexed-foreign-key",
                            file_path,
                            &clip_snippet(clean, 120),
                            *line_no as f64,
                        ));
                    }
                }
            }
        }
    }
}

// ─── Prisma checks ───────────────────────────────────────────────────────────

static PRISMA_REL_FIELDS_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"@relation\([^)]*fields\s*:\s*\[([^\]]+)\]").unwrap());

fn check_prisma(content: &str, file_path: &str, out: &mut Vec<Finding>) {
    for model in parse_prisma(content) {
        for field in &model.fields {
            if field.field_type.trim_end_matches(['?', '[' ,']']) == "Float"
                && is_monetary_field_name(&field.name)
            {
                out.push(finding(
                    "float-monetary-column",
                    file_path,
                    &clip_snippet(&field.snippet, 120),
                    field.line as f64,
                ));
            }
            if let Some(cap) = PRISMA_REL_FIELDS_RE.captures(&field.rest) {
                let first_fk = cap[1].split(',').next().unwrap_or("").trim().to_string();
                if !first_fk.is_empty() && !model.indexed_leading_cols.contains(&first_fk) {
                    out.push(finding(
                        "unindexed-foreign-key",
                        file_path,
                        &clip_snippet(&field.snippet, 120),
                        field.line as f64,
                    ));
                }
            }
        }
    }
}

// ─── JS/TS checks ────────────────────────────────────────────────────────────

fn is_inside_js_loop(node: Node<'_>, src: &str) -> bool {
    if has_ancestor(
        node,
        &[
            "for_statement",
            "for_in_statement",
            "while_statement",
            "do_statement",
        ],
    ) {
        return true;
    }
    // Check `.map(...)` / `.forEach(...)` / `.flatMap(...)` callbacks
    let mut cur = node.parent();
    while let Some(p) = cur {
        if matches!(p.kind(), "arrow_function" | "function_expression" | "function") {
            if let Some(args_parent) = p.parent() {
                if args_parent.kind() == "arguments" {
                    if let Some(call) = args_parent.parent() {
                        if call.kind() == "call_expression" {
                            let m = callee_method(call_callee_text(call, src));
                            if matches!(m, "map" | "forEach" | "flatMap" | "reduce") {
                                return true;
                            }
                        }
                    }
                }
            }
            return false;
        }
        cur = p.parent();
    }
    false
}

fn is_db_query_call_js(callee: &str) -> bool {
    let method = callee_method(callee);
    if !matches!(
        method,
        "findUnique"
            | "findFirst"
            | "findMany"
            | "findOne"
            | "findById"
            | "findAll"
            | "query"
            | "execute"
            | "raw"
            | "$queryRaw"
            | "$queryRawUnsafe"
    ) {
        return false;
    }
    let lower = callee.to_ascii_lowercase();
    lower.contains("prisma")
        || lower.contains("db")
        || lower.contains("pool")
        || lower.contains("knex")
        || lower.contains("tx.")
        || lower.contains("client.")
        || lower.contains("repo")
        || lower.contains("session")
        || matches!(
            method,
            "findUnique" | "findFirst" | "findMany" | "findOne" | "findById" | "findAll" | "$queryRaw" | "$queryRawUnsafe"
        )
}

fn is_inside_js_transaction(node: Node<'_>, src: &str) -> bool {
    let mut cur = node.parent();
    while let Some(p) = cur {
        if matches!(p.kind(), "arrow_function" | "function_expression" | "function") {
            if let Some(args_parent) = p.parent() {
                if args_parent.kind() == "arguments" {
                    if let Some(call) = args_parent.parent() {
                        if call.kind() == "call_expression" {
                            let m = callee_method(call_callee_text(call, src));
                            if matches!(m, "$transaction" | "transaction") {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        cur = p.parent();
    }
    false
}

fn is_external_io_call_js(callee: &str) -> bool {
    let method = callee_method(callee);
    callee == "fetch"
        || callee == "globalThis.fetch"
        || callee.starts_with("axios")
        || callee.starts_with("got.")
        || callee == "got"
        || callee == "undici.request"
        || callee.starts_with("stripe.")
        || matches!(method, "sendMail" | "publish" | "sendEmail")
}

fn check_js_ts(root: Node<'_>, src: &str, file_path: &str, out: &mut Vec<Finding>) {
    walk_tree(root, &mut |node| {
        if node.kind() != "call_expression" {
            return;
        }
        let callee = call_callee_text(node, src);
        let method = callee_method(callee);
        let args = call_args(node);
        let args_txt: String = args
            .iter()
            .map(|a| node_text(*a, src))
            .collect::<Vec<_>>()
            .join(" ");

        // 1. query-in-loop
        if is_db_query_call_js(callee) && is_inside_js_loop(node, src) {
            out.push(finding(
                "query-in-loop",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }

        // 2. unbounded-select (ORM findMany / findAll)
        if matches!(method, "findMany" | "findAll") {
            let bounded = args_txt.contains("take:")
                || args_txt.contains("take :")
                || args_txt.contains("limit:")
                || args_txt.contains("limit :")
                || args_txt.contains("first:");
            if !bounded {
                out.push(finding(
                    "unbounded-select",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            }
        }

        // 3. transaction-external-io
        if is_external_io_call_js(callee) && is_inside_js_transaction(node, src) {
            out.push(finding(
                "transaction-external-io",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }

        // 4. unsafe-destructive-migration (Knex / TypeORM migration calls)
        if matches!(method, "dropTable" | "dropTableIfExists" | "dropColumn") {
            out.push(finding(
                "unsafe-destructive-migration",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }
    });
}

// ─── Python checks ───────────────────────────────────────────────────────────

fn is_inside_py_transaction(node: Node<'_>, src: &str) -> bool {
    let mut cur = node.parent();
    while let Some(p) = cur {
        if p.kind() == "with_statement" {
            let txt = node_text(p, src);
            let head = txt.lines().next().unwrap_or("");
            if head.contains(".begin(")
                || head.contains(".atomic(")
                || head.contains(".transaction(")
            {
                return true;
            }
        }
        cur = p.parent();
    }
    false
}

fn check_python(root: Node<'_>, src: &str, file_path: &str, out: &mut Vec<Finding>) {
    walk_tree(root, &mut |node| {
        if node.kind() != "call" {
            return;
        }
        let callee = call_callee_text(node, src);
        let method = callee_method(callee);
        let args = call_args(node);
        let args_txt: String = args
            .iter()
            .map(|a| node_text(*a, src))
            .collect::<Vec<_>>()
            .join(" ");

        // 1. unsafe-destructive-migration (Alembic `op.*`)
        if callee == "op.drop_table"
            || callee == "op.drop_column"
            || (callee == "op.add_column"
                && args_txt.contains("nullable=False")
                && !args_txt.contains("server_default"))
            || (callee == "op.alter_column" && args_txt.contains("type_="))
            || (callee == "op.create_index" && !args_txt.contains("postgresql_concurrently=True"))
        {
            out.push(finding(
                "unsafe-destructive-migration",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }

        // 2. query-in-loop
        let is_py_query = matches!(
            method,
            "execute" | "executemany" | "get" | "filter" | "fetchone" | "fetchall"
        ) && (callee.contains("session.")
            || callee.contains("cursor.")
            || callee.contains(".objects.")
            || callee.contains("db."));
        if is_py_query
            && has_ancestor(
                node,
                &[
                    "for_statement",
                    "while_statement",
                    "list_comprehension",
                    "generator_expression",
                    "set_comprehension",
                ],
            )
        {
            out.push(finding(
                "query-in-loop",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }

        // 3. unbounded-select (`.all()` on ORM query without limit or slice)
        if method == "all"
            && (callee.contains("query(") || callee.contains(".objects."))
        {
            // Check parent for subscript slice (`[:50]`) or callee chain for `.limit(`
            let parent_is_slice = node
                .parent()
                .map(|p| p.kind() == "subscript")
                .unwrap_or(false);
            let call_full = node_text(node, src);
            if !parent_is_slice && !call_full.contains(".limit(") && !call_full.contains(".first(") {
                out.push(finding(
                    "unbounded-select",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            }
        }

        // 4. transaction-external-io
        let is_py_ext_io = callee.starts_with("requests.")
            || callee.starts_with("httpx.")
            || callee.starts_with("urllib.")
            || callee.starts_with("stripe.")
            || matches!(method, "send_mail" | "send_email" | "publish");
        if is_py_ext_io && is_inside_py_transaction(node, src) {
            out.push(finding(
                "transaction-external-io",
                file_path,
                &node_snippet(node, src),
                node_line(node) as f64,
            ));
        }

        // 5. float-monetary-column in SQLAlchemy / Django Column/Field definitions
        if matches!(method, "Column" | "FloatField" | "mapped_column")
            && (args_txt.contains("Float") || method == "FloatField")
        {
            let col_name = find_ancestor(node, &["assignment"])
                .and_then(|a| a.child_by_field_name("left"))
                .map(|l| node_text(l, src).trim().to_string())
                .or_else(|| {
                    args.first()
                        .map(|a| unquote_py_string(node_text(*a, src)).to_string())
                })
                .unwrap_or_default();
            if is_monetary_field_name(&col_name) {
                out.push(finding(
                    "float-monetary-column",
                    file_path,
                    &node_snippet(node, src),
                    node_line(node) as f64,
                ));
            }
        }
    });
}
