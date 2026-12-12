//! Structural parsers for non-tree-sitter backend contract and infra formats:
//! OpenAPI (YAML/JSON), GraphQL SDL, Prisma schema, Dockerfile/Containerfile,
//! and `.env*` key-value files.

use serde_json::Value;

// ─── OpenAPI ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct OpenApiOp {
    pub path: String,
    pub method: String,
    pub line: usize,
    pub snippet: String,
    pub has_rate_limit: bool,
    pub has_pagination_params: bool,
}

#[derive(Debug, Clone, Default)]
pub struct OpenApiSpec {
    pub spec_line: usize,
    pub has_health_path: bool,
    pub operations: Vec<OpenApiOp>,
}

const HTTP_METHODS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];

fn strip_yaml_comment(line: &str) -> &str {
    let mut in_quote: Option<char> = None;
    let bytes = line.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        let ch = b as char;
        if let Some(q) = in_quote {
            if ch == q && (i == 0 || bytes[i - 1] != b'\\') {
                in_quote = None;
            }
        } else if ch == '\'' || ch == '"' {
            in_quote = Some(ch);
        } else if ch == '#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            return &line[..i];
        }
    }
    line
}

pub fn is_health_route(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains("/health")
        || lower.contains("/ready")
        || lower.contains("/live")
        || lower.ends_with("/ping")
        || lower.contains("/status")
}

pub fn is_auth_or_public_route(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [
        "/login",
        "/signin",
        "/sign-in",
        "/register",
        "/signup",
        "/sign-up",
        "/forgot-password",
        "/reset-password",
        "/token",
        "/oauth/token",
        "/auth/",
        "/otp",
        "/verify",
    ]
    .iter()
    .any(|pat| lower.contains(pat))
}

pub fn is_collection_route(path: &str) -> bool {
    let clean = path.split('?').next().unwrap_or(path).trim_end_matches('/');
    if clean.is_empty() || clean == "/" || is_health_route(clean) || is_auth_or_public_route(clean) {
        return false;
    }
    let last = clean.rsplit('/').next().unwrap_or("");
    if last.is_empty()
        || last.starts_with(':')
        || (last.starts_with('{') && last.ends_with('}'))
        || (last.starts_with('<') && last.ends_with('>'))
    {
        return false;
    }
    let lower = last.to_ascii_lowercase();
    // Plural noun heuristic (excluding words ending in ss/us/is/status)
    lower.ends_with('s')
        && !lower.ends_with("ss")
        && !lower.ends_with("us")
        && !lower.ends_with("is")
        && lower != "status"
        && lower != "metrics"
}

fn has_pagination_word(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "cursor",
        "after",
        "before",
        "limit",
        "page",
        "page_size",
        "pagesize",
        "per_page",
        "perpage",
        "offset",
        "take",
        "skip",
        "first",
    ]
    .iter()
    .any(|w| {
        lower
            .match_indices(w)
            .any(|(idx, _)| {
                let before_ok = idx == 0 || !lower.as_bytes()[idx - 1].is_ascii_alphanumeric();
                let after = idx + w.len();
                let after_ok = after >= lower.len() || !lower.as_bytes()[after].is_ascii_alphanumeric();
                before_ok && after_ok
            })
    })
}

pub fn parse_openapi(content: &str) -> OpenApiSpec {
    let trimmed = content.trim_start();
    if trimmed.starts_with('{') {
        if let Ok(val) = serde_json::from_str::<Value>(content) {
            return parse_openapi_json(&val);
        }
    }
    parse_openapi_yaml(content)
}

fn parse_openapi_json(val: &Value) -> OpenApiSpec {
    let mut spec = OpenApiSpec {
        spec_line: 1,
        ..Default::default()
    };
    let Some(paths) = val.get("paths").and_then(Value::as_object) else {
        return spec;
    };
    for (path_key, path_obj) in paths {
        if is_health_route(path_key) {
            spec.has_health_path = true;
        }
        let Some(methods) = path_obj.as_object() else {
            continue;
        };
        let path_params = path_obj
            .get("parameters")
            .map(|v| v.to_string())
            .unwrap_or_default();
        for (method, op) in methods {
            let m_lower = method.to_ascii_lowercase();
            if !HTTP_METHODS.contains(&m_lower.as_str()) {
                continue;
            }
            let op_str = op.to_string();
            let op_lower = op_str.to_ascii_lowercase();
            let has_rate_limit = op_lower.contains("x-ratelimit")
                || op_lower.contains("x-rate-limit")
                || op_lower.contains("rate-limit")
                || op_lower.contains("429");
            let params_str = op
                .get("parameters")
                .map(|v| v.to_string())
                .unwrap_or_default();
            let has_pagination_params =
                has_pagination_word(&params_str) || has_pagination_word(&path_params);
            spec.operations.push(OpenApiOp {
                path: path_key.clone(),
                method: m_lower,
                line: 1,
                snippet: format!("{method} {path_key}"),
                has_rate_limit,
                has_pagination_params,
            });
        }
    }
    spec
}

fn parse_openapi_yaml(content: &str) -> OpenApiSpec {
    let mut spec = OpenApiSpec {
        spec_line: 1,
        ..Default::default()
    };
    let lines: Vec<&str> = content.lines().collect();
    for (idx, line) in lines.iter().enumerate() {
        let clean = strip_yaml_comment(line).trim();
        if clean.starts_with("openapi:") || clean.starts_with("swagger:") {
            spec.spec_line = idx + 1;
            break;
        }
    }

    let mut in_paths = false;
    let mut paths_indent = 0usize;
    let mut cur_path: Option<(String, usize, usize)> = None; // (path, indent, line)
    let mut cur_op: Option<(String, usize, usize, String, bool, bool)> = None; // (method, indent, line, snippet, rate, pag)

    let flush_op = |cur_op: &mut Option<(String, usize, usize, String, bool, bool)>,
                    cur_path: &Option<(String, usize, usize)>,
                    spec: &mut OpenApiSpec| {
        if let (Some((method, _, line, snippet, rate, pag)), Some((path, _, _))) =
            (cur_op.take(), cur_path)
        {
            spec.operations.push(OpenApiOp {
                path: path.clone(),
                method,
                line,
                snippet,
                has_rate_limit: rate,
                has_pagination_params: pag,
            });
        }
    };

    for (idx, raw) in lines.iter().enumerate() {
        let line_no = idx + 1;
        let clean = strip_yaml_comment(raw);
        let trimmed = clean.trim();
        if trimmed.is_empty() {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();

        if !in_paths {
            if trimmed == "paths:" || trimmed.starts_with("paths:") {
                in_paths = true;
                paths_indent = indent;
            }
            continue;
        }

        if indent <= paths_indent {
            flush_op(&mut cur_op, &cur_path, &mut spec);
            cur_path = None;
            in_paths = false;
            continue;
        }

        if let Some((_, p_indent, _)) = &cur_path {
            if indent <= *p_indent && !trimmed.starts_with('/') {
                flush_op(&mut cur_op, &cur_path, &mut spec);
                cur_path = None;
            }
        }

        if trimmed.starts_with('/') && trimmed.contains(':') {
            flush_op(&mut cur_op, &cur_path, &mut spec);
            let path_key = trimmed
                .split(':')
                .next()
                .unwrap_or("")
                .trim()
                .trim_matches(['"', '\''])
                .to_string();
            if is_health_route(&path_key) {
                spec.has_health_path = true;
            }
            cur_path = Some((path_key, indent, line_no));
            continue;
        }

        if let Some((path, p_indent, p_line)) = &cur_path {
            if indent > *p_indent {
                let maybe_method = trimmed.trim_end_matches(':').to_ascii_lowercase();
                if HTTP_METHODS.contains(&maybe_method.as_str()) && trimmed.ends_with(':') {
                    flush_op(&mut cur_op, &cur_path, &mut spec);
                    cur_op = Some((
                        maybe_method,
                        indent,
                        *p_line,
                        format!("{trimmed} {path}"),
                        false,
                        false,
                    ));
                    continue;
                }
                if let Some((_, op_indent, _, _, rate, pag)) = &mut cur_op {
                    if indent > *op_indent {
                        let lower = trimmed.to_ascii_lowercase();
                        if lower.contains("x-ratelimit")
                            || lower.contains("x-rate-limit")
                            || lower.contains("ratelimit")
                            || lower == "'429':"
                            || lower == "\"429\":"
                            || lower == "429:"
                        {
                            *rate = true;
                        }
                        if has_pagination_word(&lower) {
                            *pag = true;
                        }
                    }
                }
            }
        }
    }
    flush_op(&mut cur_op, &cur_path, &mut spec);
    spec
}

// ─── GraphQL ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct GraphQlField {
    pub name: String,
    pub return_type: String,
    pub args: String,
    pub line: usize,
    pub snippet: String,
}

pub fn parse_graphql_query_fields(content: &str) -> Vec<GraphQlField> {
    let mut fields = Vec::new();
    let mut in_query = false;
    let mut brace_depth = 0usize;

    for (idx, raw) in content.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if !in_query {
            if (line.starts_with("type Query") || line.starts_with("extend type Query"))
                && line.contains('{')
            {
                in_query = true;
                brace_depth = line.matches('{').count().saturating_sub(line.matches('}').count());
            }
            continue;
        }

        if brace_depth == 1 && !line.starts_with('}') && line.contains(':') {
            // Format: fieldName(args): ReturnType
            let (left, right) = match line.rfind(':') {
                Some(colon) => (&line[..colon], line[colon + 1..].trim()),
                None => continue,
            };
            let (name, args) = if let Some(paren) = left.find('(') {
                let end_paren = left.rfind(')').unwrap_or(left.len());
                (
                    left[..paren].trim().to_string(),
                    left[paren + 1..end_paren].trim().to_string(),
                )
            } else {
                (left.trim().to_string(), String::new())
            };
            if !name.is_empty() {
                fields.push(GraphQlField {
                    name,
                    return_type: right.to_string(),
                    args,
                    line: line_no,
                    snippet: line.to_string(),
                });
            }
        }

        brace_depth = brace_depth
            .saturating_add(line.matches('{').count())
            .saturating_sub(line.matches('}').count());
        if brace_depth == 0 {
            in_query = false;
        }
    }
    fields
}

// ─── Prisma ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct PrismaField {
    pub name: String,
    pub field_type: String,
    pub rest: String,
    pub line: usize,
    pub snippet: String,
}

#[derive(Debug, Clone, Default)]
pub struct PrismaModel {
    pub name: String,
    pub fields: Vec<PrismaField>,
    pub indexed_leading_cols: Vec<String>,
}

pub fn parse_prisma(content: &str) -> Vec<PrismaModel> {
    let mut models = Vec::new();
    let mut cur: Option<PrismaModel> = None;

    for (idx, raw) in content.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if cur.is_none() {
            if let Some(rest) = line.strip_prefix("model ") {
                let name = rest.split_whitespace().next().unwrap_or("").to_string();
                if line.contains('{') && !name.is_empty() {
                    cur = Some(PrismaModel {
                        name,
                        ..Default::default()
                    });
                }
            }
            continue;
        }
        let model = cur.as_mut().unwrap();
        if line.starts_with('}') {
            models.push(cur.take().unwrap());
            continue;
        }
        if line.starts_with("@@index") || line.starts_with("@@unique") || line.starts_with("@@id") {
            if let (Some(l), Some(r)) = (line.find('['), line.find(']')) {
                let cols: Vec<String> = line[l + 1..r]
                    .split(',')
                    .map(|c| c.trim().split('(').next().unwrap_or("").trim().to_string())
                    .filter(|c| !c.is_empty())
                    .collect();
                if let Some(first) = cols.first() {
                    model.indexed_leading_cols.push(first.clone());
                }
            }
            continue;
        }
        if line.starts_with("@@") {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else { continue };
        let Some(field_type) = parts.next() else { continue };
        let rest = parts.collect::<Vec<_>>().join(" ");
        if rest.contains("@unique") || rest.contains("@id") {
            model.indexed_leading_cols.push(name.to_string());
        }
        model.fields.push(PrismaField {
            name: name.to_string(),
            field_type: field_type.to_string(),
            rest,
            line: line_no,
            snippet: raw.trim().to_string(),
        });
    }
    models
}

// ─── Dockerfile ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct DockerfileLine {
    pub instruction: String,
    pub rest: String,
    pub line: usize,
    pub snippet: String,
}

pub fn parse_dockerfile(content: &str) -> Vec<DockerfileLine> {
    let mut out = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let start_line = i + 1;
        let trimmed = lines[i].trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }
        let mut combined = trimmed.to_string();
        while combined.ends_with('\\') && i + 1 < lines.len() {
            combined.pop();
            i += 1;
            let next = lines[i].trim();
            if !next.starts_with('#') {
                combined.push(' ');
                combined.push_str(next);
            }
        }
        let mut parts = combined.splitn(2, char::is_whitespace);
        let instr = parts.next().unwrap_or("").to_ascii_uppercase();
        let rest = parts.next().unwrap_or("").trim().to_string();
        out.push(DockerfileLine {
            instruction: instr,
            rest,
            line: start_line,
            snippet: trimmed.to_string(),
        });
        i += 1;
    }
    out
}

// ─── .env* ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct EnvEntry {
    pub key: String,
    pub value: String,
    pub line: usize,
    pub snippet: String,
}

pub fn parse_env(content: &str) -> Vec<EnvEntry> {
    let mut out = Vec::new();
    for (idx, raw) in content.lines().enumerate() {
        let line_no = idx + 1;
        let mut line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("export ") {
            line = rest.trim();
        }
        let Some(eq) = line.find('=') else { continue };
        let key = line[..eq].trim().to_string();
        let val_raw = strip_yaml_comment(line[eq + 1..].trim()).trim();
        let value = val_raw
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| val_raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(val_raw)
            .to_string();
        if !key.is_empty() {
            out.push(EnvEntry {
                key,
                value,
                line: line_no,
                snippet: raw.trim().to_string(),
            });
        }
    }
    out
}
