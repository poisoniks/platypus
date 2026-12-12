//! `ARCHITECTURE.md` parser: YAML frontmatter subset (including flow and block
//! sequences like `layers.order: [domain, application, infrastructure, transport]`)
//! and canonical C4-informed H2 section presence.

use crate::util::js_trim;
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{Map, Value};

pub const CANONICAL_SECTIONS: [&str; 8] = [
    "System Overview",
    "Containers & Module Boundaries",
    "Domain Model & Data Ownership",
    "API & Event Contracts",
    "Authn, Authz & Tenant Isolation",
    "Resilience, Concurrency & Transactions",
    "Observability & Operations",
    "Architectural Do's and Don'ts",
];

pub const REQUIRED_COVERAGE_SECTIONS: [(&str, Option<&str>); 3] = [
    ("Containers & Module Boundaries", Some("layers")),
    ("Domain Model & Data Ownership", Some("data")),
    ("API & Event Contracts", Some("api")),
];

pub struct ArchitectureModel {
    pub frontmatter: Option<Map<String, Value>>,
    /// Canonical section names present in `ARCHITECTURE.md`.
    pub sections: Vec<&'static str>,
}

impl ArchitectureModel {
    pub fn has_section(&self, key: &str) -> bool {
        let target = key.to_lowercase();
        self.sections.iter().any(|s| s.to_lowercase() == target)
    }
}

fn split_lines(md: &str) -> Vec<&str> {
    md.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect()
}

/// Parse YAML frontmatter block and return `(frontmatter, body)`.
fn parse_frontmatter(md: &str) -> (Option<Map<String, Value>>, String) {
    let lines = split_lines(md);
    if lines.first().map(|l| js_trim(l)) != Some("---") {
        return (None, md.to_string());
    }
    let mut end: Option<usize> = None;
    for (i, l) in lines.iter().enumerate().skip(1) {
        if js_trim(l) == "---" {
            end = Some(i);
            break;
        }
    }
    let Some(end) = end else { return (None, md.to_string()) };
    let yaml = lines[1..end].join("\n");
    let body = lines[end + 1..].join("\n");
    (Some(parse_yaml_subset(&yaml)), body)
}

fn find_top_level_colon(s: &str) -> Option<usize> {
    let chars: Vec<char> = s.chars().collect();
    let mut in_quote: Option<char> = None;
    for i in 0..chars.len() {
        let ch = chars[i];
        if let Some(q) = in_quote {
            if ch == q && (i == 0 || chars[i - 1] != '\\') {
                in_quote = None;
            }
        } else if ch == '"' || ch == '\'' {
            in_quote = Some(ch);
        } else if ch == ':' && chars.get(i + 1).is_none_or(|n| n.is_whitespace()) {
            return Some(i);
        }
    }
    None
}

fn unquote_yaml_key(key: &str) -> String {
    let c: Vec<char> = key.chars().collect();
    if c.len() >= 2 && ((c[0] == '"' && c[c.len() - 1] == '"') || (c[0] == '\'' && c[c.len() - 1] == '\'')) {
        return c[1..c.len() - 1].iter().collect();
    }
    if c.len() == 1 && (c[0] == '"' || c[0] == '\'') {
        return String::new();
    }
    key.to_string()
}

fn strip_inline_yaml_comment(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut in_quote: Option<char> = None;
    for i in 0..chars.len() {
        let ch = chars[i];
        if let Some(q) = in_quote {
            if ch == q && (i == 0 || chars[i - 1] != '\\') {
                in_quote = None;
            }
        } else if ch == '"' || ch == '\'' {
            in_quote = Some(ch);
        } else if ch == '#' && (i == 0 || chars[i - 1].is_whitespace()) {
            let head: String = chars[..i].iter().collect();
            return head.trim_end().to_string();
        }
    }
    s.to_string()
}

fn unescape_yaml_double_quoted(body: &str) -> String {
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch != '\\' || i == chars.len() - 1 {
            out.push(ch);
            i += 1;
            continue;
        }
        let next = chars[i + 1];
        let simple = match next {
            '0' => Some('\0'),
            'a' => Some('\x07'),
            'b' => Some('\x08'),
            't' => Some('\t'),
            'n' => Some('\n'),
            'v' => Some('\x0b'),
            'f' => Some('\x0c'),
            'r' => Some('\r'),
            'e' => Some('\x1b'),
            ' ' => Some(' '),
            '"' => Some('"'),
            '/' => Some('/'),
            '\\' => Some('\\'),
            'N' => Some('\u{85}'),
            '_' => Some('\u{a0}'),
            'L' => Some('\u{2028}'),
            'P' => Some('\u{2029}'),
            _ => None,
        };
        if let Some(c) = simple {
            out.push(c);
            i += 2;
            continue;
        }
        let hex_len = match next {
            'x' => Some(2),
            'u' => Some(4),
            'U' => Some(8),
            _ => None,
        };
        if let Some(hl) = hex_len {
            let hex: String = chars[(i + 2).min(chars.len())..(i + 2 + hl).min(chars.len())].iter().collect();
            if hex.chars().count() == hl && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                    if cp <= 0x10ffff {
                        out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        i += 2 + hl;
                        continue;
                    }
                }
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

fn parse_flow_sequence(inner: &str) -> Value {
    let trimmed = js_trim(inner);
    if trimmed.is_empty() {
        return Value::Array(Vec::new());
    }
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let chars: Vec<char> = trimmed.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if let Some(q) = quote {
            if ch == q && (i == 0 || chars[i - 1] != '\\') {
                quote = None;
            }
            cur.push(ch);
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
            cur.push(ch);
        } else if ch == ',' {
            let s = js_trim(&cur);
            if !s.is_empty() {
                items.push(parse_scalar(s));
            }
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    let s = js_trim(&cur);
    if !s.is_empty() {
        items.push(parse_scalar(s));
    }
    Value::Array(items)
}

fn parse_scalar(raw: &str) -> Value {
    let s = js_trim(raw);
    if s.starts_with('[') && s.ends_with(']') && s.len() >= 2 {
        return parse_flow_sequence(&s[1..s.len() - 1]);
    }
    let c: Vec<char> = s.chars().collect();
    if c.len() >= 2 && c[0] == '"' && c[c.len() - 1] == '"' {
        let inner: String = c[1..c.len() - 1].iter().collect();
        return Value::String(unescape_yaml_double_quoted(&inner));
    }
    if c.len() >= 2 && c[0] == '\'' && c[c.len() - 1] == '\'' {
        let inner: String = c[1..c.len() - 1].iter().collect();
        return Value::String(inner.replace("''", "'"));
    }
    if s == "true" {
        return Value::Bool(true);
    }
    if s == "false" {
        return Value::Bool(false);
    }
    if s == "null" || s == "~" {
        return Value::Null;
    }
    let d = s.strip_prefix('-').unwrap_or(s);
    if !d.is_empty() && d.chars().all(|ch| ch.is_ascii_digit()) {
        return crate::util::js_num(crate::critique_storage::js_number(s));
    }
    if let Some((a, b)) = d.split_once('.') {
        if a.chars().all(|ch| ch.is_ascii_digit()) && !b.is_empty() && b.chars().all(|ch| ch.is_ascii_digit()) {
            return crate::util::js_num(crate::critique_storage::js_number(s));
        }
    }
    Value::String(s.to_string())
}

fn parse_yaml_subset(yaml: &str) -> Map<String, Value> {
    let lines = split_lines(yaml);
    let mut root: Map<String, Value> = Map::new();
    let mut stack: Vec<(i64, Vec<String>)> = vec![(-1, vec![])];
    for raw in lines {
        if js_trim(raw).is_empty() || raw.trim_start().starts_with('#') {
            continue;
        }
        let indent = raw.chars().take_while(|c| c.is_whitespace()).count() as i64;
        let content: String = raw.chars().skip(indent as usize).collect();

        // Block sequence item: `- value`
        if let Some(rest_item) = content.strip_prefix('-').filter(|r| r.is_empty() || r.starts_with(char::is_whitespace)) {
            while stack.len() > 1 && stack.last().unwrap().0 >= indent {
                stack.pop();
            }
            let path = &stack.last().unwrap().1;
            if let Some(last_key) = path.last() {
                let parent_path = &path[..path.len() - 1];
                let parent = get_map_mut(&mut root, parent_path);
                let item_str = strip_inline_yaml_comment(js_trim(rest_item));
                let item_val = parse_scalar(&item_str);
                let entry = parent.entry(last_key.clone()).or_insert_with(|| Value::Array(Vec::new()));
                if !entry.is_array() {
                    *entry = Value::Array(Vec::new());
                }
                if let Some(arr) = entry.as_array_mut() {
                    arr.push(item_val);
                }
            }
            continue;
        }

        let Some(colon) = find_top_level_colon(&content) else { continue };
        while stack.len() > 1 && stack.last().unwrap().0 >= indent {
            stack.pop();
        }
        let cchars: Vec<char> = content.chars().collect();
        let key_raw: String = cchars[..colon].iter().collect();
        let key = unquote_yaml_key(js_trim(&key_raw));
        let rest_raw: String = cchars[colon + 1..].iter().collect();
        let rest = strip_inline_yaml_comment(js_trim(&rest_raw));
        let path = stack.last().unwrap().1.clone();
        let parent = get_map_mut(&mut root, &path);
        if rest.is_empty() {
            parent.insert(key.clone(), Value::Object(Map::new()));
            let mut p = path.clone();
            p.push(key);
            stack.push((indent, p));
        } else {
            parent.insert(key, parse_scalar(&rest));
        }
    }
    root
}

fn get_map_mut<'a>(root: &'a mut Map<String, Value>, path: &[String]) -> &'a mut Map<String, Value> {
    let mut cur = root;
    for k in path {
        let entry = cur.entry(k.clone()).or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        cur = entry.as_object_mut().unwrap();
    }
    cur
}

static H2_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^##\s+(?:\d+\.\s*)?([^:\n]+?)(?::\s*(.+))?$").unwrap());

fn normalize_apostrophes(s: &str) -> String {
    s.replace(['\u{2018}', '\u{2019}'], "'")
}

fn match_canonical_section(name: &str) -> Option<&'static str> {
    let normalized = normalize_apostrophes(name).to_lowercase();
    for c in CANONICAL_SECTIONS {
        if normalize_apostrophes(c).to_lowercase() == normalized {
            return Some(c);
        }
    }
    for c in CANONICAL_SECTIONS {
        let key = normalize_apostrophes(c).to_lowercase();
        let pat = format!(r"(?-u:\b){}(?-u:\b)", regex::escape(&key));
        if Regex::new(&pat).map(|r| r.is_match(&normalized)).unwrap_or(false) {
            return Some(c);
        }
    }
    None
}

fn split_sections(md: &str) -> Vec<&'static str> {
    let mut title_seen = false;
    let mut present: Vec<&'static str> = Vec::new();
    for raw in split_lines(md) {
        let line = raw.trim_end();
        if !title_seen && line.starts_with("# ") && !line.starts_with("## ") {
            let t = js_trim(line.trim_start_matches('#').trim_start());
            title_seen = !t.is_empty();
            continue;
        }
        if let Some(m) = H2_RE.captures(line) {
            let raw_name = normalize_apostrophes(js_trim(&m[1]));
            if let Some(c) = match_canonical_section(&raw_name) {
                if !present.contains(&c) {
                    present.push(c);
                }
            }
        }
    }
    present
}

/// Parse `ARCHITECTURE.md` into its frontmatter map and canonical H2 sections.
pub fn parse_architecture_md(md: &str) -> ArchitectureModel {
    let (frontmatter, body) = parse_frontmatter(md);
    ArchitectureModel { frontmatter, sections: split_sections(&body) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spec_4_1_frontmatter_and_canonical_sections() {
        let md = r#"---
name: Acme Payments API
topology: modular-monolith
api:
  style: rest # rest | graphql | grpc | hybrid
  versioning: url-prefix # url-prefix | header | none
  pagination: cursor # cursor | offset | keyset
  errorEnvelope: rfc9457 # rfc9457 | custom | graphql-errors
data:
  primaryStore: postgresql
  idFormat: uuidv7 # uuidv7 | ulid | uuid | bigint
  migrations: prisma # prisma | drizzle | alembic | golang-migrate | flyway | sql
layers:
  order: [domain, application, infrastructure, transport]
observability:
  logging: pino-json
  tracing: opentelemetry
resilience:
  defaultTimeoutMs: 5000
---

# Acme Payments API

## System Overview
## Containers & Module Boundaries
## Domain Model & Data Ownership
## API & Event Contracts
## Authn, Authz & Tenant Isolation
## Resilience, Concurrency & Transactions
## Observability & Operations
## Architectural Do's and Don'ts
"#;
        let model = parse_architecture_md(md);
        let fm = model.frontmatter.as_ref().unwrap();
        assert_eq!(fm.get("name").and_then(Value::as_str), Some("Acme Payments API"));
        assert_eq!(fm.get("topology").and_then(Value::as_str), Some("modular-monolith"));
        assert_eq!(fm.get("api").and_then(|v| v.get("style")).and_then(Value::as_str), Some("rest"));
        assert_eq!(fm.get("api").and_then(|v| v.get("errorEnvelope")).and_then(Value::as_str), Some("rfc9457"));
        assert_eq!(fm.get("data").and_then(|v| v.get("migrations")).and_then(Value::as_str), Some("prisma"));
        assert_eq!(
            fm.get("layers").and_then(|v| v.get("order")).and_then(Value::as_array),
            Some(&vec![
                Value::String("domain".into()),
                Value::String("application".into()),
                Value::String("infrastructure".into()),
                Value::String("transport".into()),
            ])
        );
        assert_eq!(fm.get("resilience").and_then(|v| v.get("defaultTimeoutMs")).and_then(Value::as_i64), Some(5000));
        assert_eq!(model.sections.len(), 8);
    }

    #[test]
    fn parses_block_sequences() {
        let md = "---\nlayers:\n  order:\n    - domain\n    - transport\n---\n";
        let model = parse_architecture_md(md);
        let order = model
            .frontmatter
            .as_ref()
            .and_then(|f| f.get("layers"))
            .and_then(|l| l.get("order"))
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(order, &vec![Value::String("domain".into()), Value::String("transport".into())]);
    }
}
