//! A compact map of a long `ARCHITECTURE.md`, built by fixed code, that `context`
//! carries in place of the full file: its frontmatter conventions (topology, API,
//! data, layers, observability, resilience), North Star, named rules, Do and
//! Don't leads, the files it points at, and where the full file is.

use crate::architecture_parser::parse_architecture_md;
use serde_json::Value;
use std::path::Path;

/// Bytes a document may take in `context` before it is carried as a map.
pub const MAP_BUDGET: usize = 1600;
/// Bytes the map itself may take (about 600 tokens).
pub const MAP_SIZE: usize = 2400;
/// Marks an `ARCHITECTURE.md` that `architecture-compact` wrote as its map:
/// `context` carries its body as written, never a map of a map.
pub const MAP_MARKER: &str = "<!-- platypus:architecture-map -->";
const LINE_MAX: usize = 280;
const MAX_MAP_PATHS: usize = 8;

/// The map of `arch`, whose file is `path`; mentioned files are checked under `root`.
pub fn map(arch: &str, root: &Path, path: &str) -> String {
    let fm = parse_architecture_md(arch).frontmatter.unwrap_or_default();
    let mut head = Vec::new();
    if let Some(name) = fm.get("name").and_then(Value::as_str) {
        head.push(format!("Name: {name}"));
    }
    if let Some(topology) = fm.get("topology").and_then(Value::as_str) {
        head.push(format!("Topology: {topology}"));
    }
    if let Some(api) = fm.get("api").and_then(Value::as_object) {
        let parts: Vec<String> = ["style", "versioning", "pagination", "errorEnvelope"]
            .iter()
            .filter_map(|k| api.get(*k).and_then(Value::as_str).map(|v| format!("{k} {v}")))
            .collect();
        if !parts.is_empty() {
            head.push(format!("API: {}", parts.join(", ")));
        }
    }
    if let Some(data) = fm.get("data").and_then(Value::as_object) {
        let parts: Vec<String> = ["primaryStore", "idFormat", "migrations"]
            .iter()
            .filter_map(|k| data.get(*k).and_then(Value::as_str).map(|v| format!("{k} {v}")))
            .collect();
        if !parts.is_empty() {
            head.push(format!("Data: {}", parts.join(", ")));
        }
    }
    if let Some(order) = fm.get("layers").and_then(|v| v.get("order")).and_then(Value::as_array) {
        let layers: Vec<&str> = order.iter().filter_map(Value::as_str).collect();
        if !layers.is_empty() {
            head.push(format!("Layers: {}", layers.join(" -> ")));
        }
    }
    if let Some(obs) = fm.get("observability").and_then(Value::as_object) {
        let parts: Vec<String> = ["logging", "tracing"]
            .iter()
            .filter_map(|k| obs.get(*k).and_then(Value::as_str).map(|v| format!("{k} {v}")))
            .collect();
        if !parts.is_empty() {
            head.push(format!("Observability: {}", parts.join(", ")));
        }
    }
    if let Some(res) = fm.get("resilience").and_then(Value::as_object) {
        if let Some(t) = res.get("defaultTimeoutMs").and_then(|v| {
            v.as_i64().map(|n| n.to_string()).or_else(|| v.as_str().map(str::to_string))
        }) {
            head.push(format!("Resilience: defaultTimeoutMs {t}"));
        }
    }

    let body = body_lines(arch);
    let mut rules = Vec::new();
    let mut invariants = Vec::new();
    let mut dos = Vec::new();
    let mut donts = Vec::new();
    let mut paths: Vec<String> = Vec::new();
    let mut section = Section::Other;
    let mut invariant_level: Option<usize> = None;

    for line in &body {
        let t = line.trim();
        if t.starts_with('#') {
            let heading = t.trim_start_matches('#').trim();
            section = Section::of(heading);
            let level = t.len() - t.trim_start_matches('#').len();
            let lower = heading.to_lowercase();
            if ["invariant", "boundary", "contract", "resilience"].iter().any(|w| lower.contains(w)) {
                invariant_level = Some(invariant_level.map_or(level, |l| l.min(level)));
            } else if invariant_level.is_some_and(|l| level <= l) {
                invariant_level = None;
            }
        }
        if let Some(star) = north_star(t) {
            head.push(format!("North Star: {star}"));
        } else if let Some(rule) = named_rule(t) {
            rules.push(rule);
        } else if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            let plain = item.replace("**", "");
            let kind = match section {
                Section::Do | Section::Dont => section,
                Section::Other => match plain.split_whitespace().next().map(|w| w.trim_end_matches([':', '.'])) {
                    Some("Don't" | "Don’t" | "Never") => Section::Dont,
                    Some("Do") if plain.starts_with("Do not ") => Section::Dont,
                    Some("Do") => Section::Do,
                    _ => Section::Other,
                },
            };
            let lead = first_sentence(plain.trim());
            match kind {
                Section::Do => dos.push(lead),
                Section::Dont => donts.push(lead),
                Section::Other if invariant_level.is_some() && item.starts_with("**") => {
                    invariants.push(lead.replace('`', ""));
                }
                Section::Other => {}
            }
        }
        for candidate in path_mentions(t) {
            if paths.len() < MAX_MAP_PATHS && !paths.contains(&candidate) && is_relative_path(&candidate) && root.join(&candidate).exists() {
                paths.push(candidate);
            }
        }
    }

    let mut tail: Vec<String> = paths.iter().map(|p| format!("Map: {p}")).collect();
    tail.push(format!("Full: {path} (read a section when you need its detail)"));

    let mut lists = [
        ("Rules:", rules, 0usize),
        ("Invariants:", invariants, 0),
        ("Don't:", donts, 0),
        ("Do:", dos, 0),
    ];
    loop {
        let out = render(&head, &lists, &tail);
        if out.len() <= MAP_SIZE {
            return out;
        }
        let (i, at) = if !lists[3].1.is_empty() {
            (3, lists[3].1.len() - 1)
        } else if let Some(i) = [1, 0, 2].into_iter().find(|&i| lists[i].1.len() > 1) {
            (i, lists[i].1.len() - 1)
        } else {
            return capped(&out, &tail);
        };
        lists[i].1.remove(at);
        lists[i].2 += 1;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Do,
    Dont,
    Other,
}

impl Section {
    fn of(heading: &str) -> Section {
        let h = heading.trim_end_matches(':').to_lowercase().replace('’', "'");
        let h = h.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
        match h {
            "do" | "do's" | "dos" => Section::Do,
            "don't" | "don'ts" | "do not" | "donts" => Section::Dont,
            _ => Section::Other,
        }
    }
}

fn capped(out: &str, tail: &[String]) -> String {
    let pointer = tail.last().cloned().unwrap_or_default();
    let mut kept = String::new();
    for line in out.lines() {
        if *line == *pointer {
            break;
        }
        if kept.len() + line.len() + pointer.len() + 2 > MAP_SIZE {
            break;
        }
        kept.push_str(line);
        kept.push('\n');
    }
    format!("{kept}{pointer}")
}

fn short(line: String) -> String {
    if line.len() <= LINE_MAX {
        return line;
    }
    let mut cut = LINE_MAX - 3;
    while !line.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}...", &line[..cut])
}

fn render(head: &[String], lists: &[(&str, Vec<String>, usize)], tail: &[String]) -> String {
    let mut lines: Vec<String> = head.iter().cloned().map(short).collect();
    for (label, items, dropped) in lists {
        if items.is_empty() {
            continue;
        }
        lines.push(label.to_string());
        lines.extend(items.iter().map(|i| short(format!("- {i}"))));
        if *dropped > 0 {
            lines.push(format!("- (+{dropped} more)"));
        }
    }
    lines.extend(tail.iter().cloned());
    lines.join("\n")
}

fn body_lines(arch: &str) -> Vec<&str> {
    let lines: Vec<&str> = arch.lines().collect();
    if lines.first().map(|l| l.trim()) == Some("---") {
        if let Some(end) = lines.iter().skip(1).position(|l| l.trim() == "---") {
            return lines[end + 2..].to_vec();
        }
    }
    lines
}

fn north_star(line: &str) -> Option<String> {
    let idx = line.find("North Star:")?;
    let rest = line[idx + "North Star:".len()..].trim().trim_end_matches("**").trim();
    (!rest.is_empty()).then(|| rest.to_string())
}

fn named_rule(line: &str) -> Option<String> {
    let inner = line.strip_prefix("**")?;
    let end = inner.find("**")?;
    let lead = inner[..end].trim().trim_end_matches('.');
    if !lead.ends_with("Rule") && !lead.ends_with("rule") {
        return None;
    }
    let sentence = first_sentence(inner[end + 2..].trim().replace("**", "").as_str());
    Some(if sentence.is_empty() { format!("{lead}.") } else { format!("{lead}. {sentence}") })
}

fn first_sentence(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let (mut code, mut depth) = (false, 0i32);
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '`' => code = !code,
            '(' | '[' if !code => depth += 1,
            ')' | ']' if !code => depth -= 1,
            '.' | '!' | '?' if !code && depth <= 0 => {
                if chars.get(i + 1).is_none_or(|n| n.is_whitespace()) {
                    return chars[..=i].iter().collect();
                }
            }
            _ => {}
        }
    }
    text.to_string()
}

/// Backticked spans and markdown link targets that look like file paths.
pub(crate) fn path_mentions(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (i, span) in line.split('`').enumerate() {
        if i % 2 == 1 {
            found.push(span.to_string());
        }
    }
    let mut rest = line;
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        if let Some(end) = rest.find(')') {
            found.push(rest[..end].to_string());
            rest = &rest[end..];
        }
    }
    found.retain(|p| !p.is_empty() && !p.contains(char::is_whitespace) && !p.contains("://") && (p.contains('/') || p.contains('.')));
    found
}

pub(crate) fn is_relative_path(p: &str) -> bool {
    let path = Path::new(p);
    !path.is_absolute() && !p.starts_with('~') && path.components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn architecture_map_keeps_conventions_and_guardrails_in_budget() {
        let arch = "---\nname: Billing Core\ntopology: modular-monolith\napi:\n  style: rest\n  errorEnvelope: rfc9457\ndata:\n  primaryStore: postgresql\n  migrations: prisma\nlayers:\n  order: [domain, application, infrastructure, transport]\nobservability:\n  logging: pino-json\nresilience:\n  defaultTimeoutMs: 5000\n---\n\n**North Star: \"Idempotent writes and strict domain isolation.\"**\n\n**The Outbox Rule.** Every cross-context event writes to the outbox table in the same DB transaction.\n\n## Architectural Do's and Don'ts\n\n- Don't return ORM entities directly from HTTP handlers.\n";
        let out = map(arch, Path::new("/nonexistent"), "ARCHITECTURE.md");
        assert!(out.len() <= MAP_SIZE, "{} bytes:\n{out}", out.len());
        for kept in [
            "Name: Billing Core",
            "Topology: modular-monolith",
            "API: style rest, errorEnvelope rfc9457",
            "Data: primaryStore postgresql, migrations prisma",
            "Layers: domain -> application -> infrastructure -> transport",
            "Observability: logging pino-json",
            "Resilience: defaultTimeoutMs 5000",
            "The Outbox Rule.",
            "Don't return ORM entities directly from HTTP handlers.",
            "Full: ARCHITECTURE.md (read a section when you need its detail)",
        ] {
            assert!(out.contains(kept), "missing {kept:?}:\n{out}");
        }
    }

    #[test]
    fn names_only_mentioned_files_that_exist_under_the_root() {
        let root = std::env::temp_dir().join(format!("platypus-arch-map-{}", std::process::id()));
        std::fs::create_dir_all(root.join("src/domain")).unwrap();
        std::fs::write(root.join("src/domain/ledger.ts"), "").unwrap();
        let arch = "# A\n\nCore ledger in `src/domain/ledger.ts`; see [missing](src/gone.ts), `../secret.ts` and `/etc/hosts`.\n";
        let out = map(arch, &root, "ARCHITECTURE.md");
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(out, "Map: src/domain/ledger.ts\nFull: ARCHITECTURE.md (read a section when you need its detail)");
    }
}
