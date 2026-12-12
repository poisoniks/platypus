//! `platypus architecture-lookup <term>...`: one convention, container, contract or
//! `ARCHITECTURE.md` section on demand.
//!
//! `context` carries `ARCHITECTURE.md` as a map; this answers what the map leaves
//! out without reading a whole file. It looks in `ARCHITECTURE.md`'s frontmatter,
//! its sidecar (`.platypus/architecture.json`), and its sections (in
//! `.platypus/architecture-full.md` once compacted), and prints only what matches.

use crate::architecture_compact::ARCHIVE;
use crate::architecture_map::MAP_MARKER;
use crate::architecture_parser::parse_architecture_md;
use crate::jsp;
use crate::util::safe_read;
use platypus_common::Io;
use serde_json::Value;
use std::path::Path;

const SIDECAR: &str = ".platypus/architecture.json";
const OUT_SIZE: usize = 2400;
const ENTRY_SIZE: usize = 600;
const SECTION_SIZE: usize = 1400;

fn usage() -> &'static str {
    "Usage: platypus architecture-lookup <term>... [--target <path>]\n\n\
Print the architecture conventions, containers, contracts and ARCHITECTURE.md\n\
sections whose name or value contains a term (case-insensitive), each with the\n\
file it lives in: ARCHITECTURE.md's frontmatter, .platypus/architecture.json,\n\
and its sections.\n\n\
  --target <path>  Select a workspace in a monorepo."
}

struct Entry {
    name: String,
    text: String,
    at: String,
}

fn clip(s: &str, max: usize) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.len() <= max {
        return flat;
    }
    let mut cut = max.saturating_sub(1);
    while !flat.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}…", &flat[..cut])
}

fn frontmatter_entries(arch: &str, rel: &str, out: &mut Vec<Entry>) {
    fn walk(prefix: &str, v: &Value, at: &str, out: &mut Vec<Entry>) {
        match v {
            Value::Object(m) => m.iter().for_each(|(k, v)| walk(&if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") }, v, at, out)),
            Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| walk(&format!("{prefix}.{i}"), v, at, out)),
            Value::String(s) => out.push(Entry { name: prefix.to_string(), text: s.clone(), at: at.to_string() }),
            Value::Null => {}
            other => out.push(Entry { name: prefix.to_string(), text: other.to_string(), at: at.to_string() }),
        }
    }
    if let Some(fm) = parse_architecture_md(arch).frontmatter {
        walk("", &Value::Object(fm), &format!("{rel} frontmatter"), out);
    }
}

fn sidecar_entries(sidecar: &Value, at: &str, out: &mut Vec<Entry>) {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let join = |parts: &[String]| {
        parts.iter().filter(|p| !p.is_empty()).fold(String::new(), |acc, p| {
            if acc.is_empty() { p.clone() } else if acc.ends_with('.') { format!("{acc} {p}") } else { format!("{acc}. {p}") }
        })
    };
    for (group, kind) in [
        ("containers", "container"),
        ("modules", "module"),
        ("contracts", "contract"),
        ("datastores", "datastore"),
        ("adrs", "adr"),
    ] {
        for item in sidecar.get(group).and_then(Value::as_array).into_iter().flatten() {
            let name = s(item, "name");
            let label = if name.is_empty() { s(item, "id") } else { name };
            let detail = join(&[
                s(item, "boundary"),
                s(item, "responsibility"),
                s(item, "summary"),
                s(item, "description"),
                s(item, "path"),
            ]);
            if !label.is_empty() || !detail.is_empty() {
                out.push(Entry {
                    name: format!("{label} ({kind})"),
                    text: detail,
                    at: at.to_string(),
                });
            }
        }
    }
}

fn sections(doc: &str, rel: &str, term: &str) -> Vec<String> {
    let lines: Vec<&str> = doc.lines().collect();
    let level = |l: &str| if l.starts_with('#') { l.chars().take_while(|&c| c == '#').count() } else { 0 };
    let mut found = Vec::new();
    let mut fence = false;
    for (i, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("```") {
            fence = !fence;
        }
        let depth = level(line);
        if fence || depth == 0 || !line[depth..].starts_with(' ') || !line.to_lowercase().contains(term) {
            continue;
        }
        let mut inner = false;
        let end = (i + 1..lines.len())
            .find(|&j| {
                if lines[j].trim_start().starts_with("```") {
                    inner = !inner;
                }
                !inner && (1..=depth).contains(&level(lines[j])) && lines[j][level(lines[j])..].starts_with(' ')
            })
            .unwrap_or(lines.len());
        let mut body = lines[i..end].join("\n").trim_end().to_string();
        if body.len() > SECTION_SIZE {
            let mut cut = SECTION_SIZE;
            while !body.is_char_boundary(cut) {
                cut -= 1;
            }
            body.truncate(cut);
            body.push_str(&format!("\n… (continues in {rel} from line {})", i + 1));
        }
        found.push(format!("{body}\n({rel}:{})", i + 1));
    }
    found
}

pub fn lookup(arch: &str, rel: &str, dir: &Path, terms: &[String]) -> String {
    let base = Path::new(rel).parent().filter(|p| !p.as_os_str().is_empty());
    let shown = |p: &str| base.map_or(p.to_string(), |b| b.join(p).to_string_lossy().replace('\\', "/"));
    let (sidecar_rel, archive_rel) = (shown(SIDECAR), shown(ARCHIVE));
    let mut entries = Vec::new();
    frontmatter_entries(arch, rel, &mut entries);
    if let Some(sidecar) = safe_read(&dir.join(SIDECAR).to_string_lossy()).and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        sidecar_entries(&sidecar, &sidecar_rel, &mut entries);
    }
    let archived = arch.contains(MAP_MARKER).then(|| safe_read(&dir.join(ARCHIVE).to_string_lossy())).flatten();
    let (doc, doc_rel) = match &archived {
        Some(full) => (full.as_str(), archive_rel.as_str()),
        None => (arch, rel),
    };

    let terms: Vec<String> = terms.iter().map(|t| t.to_lowercase()).filter(|t| !t.is_empty()).collect();
    let mut hits: Vec<(usize, &Entry)> = entries
        .iter()
        .filter_map(|e| {
            let (name, text) = (e.name.to_lowercase(), e.text.to_lowercase());
            terms.iter().filter_map(|t| if name.contains(t.as_str()) { Some(0) } else if text.contains(t.as_str()) { Some(1) } else { None }).min().map(|rank| (rank, e))
        })
        .collect();
    hits.sort_by_key(|(rank, _)| *rank);

    let mut found_sections: Vec<String> = Vec::new();
    for s in terms.iter().flat_map(|t| sections(doc, doc_rel, t)) {
        if !found_sections.contains(&s) {
            found_sections.push(s);
        }
    }

    let mut out = String::new();
    let mut left = 0;
    for (_, e) in &hits {
        let line = format!("{}: {} ({})\n", e.name, clip(&e.text, ENTRY_SIZE), e.at);
        if out.len() + line.len() > OUT_SIZE {
            left += 1;
            continue;
        }
        out.push_str(&line);
    }
    for s in &found_sections {
        if out.len() + s.len() + 2 > OUT_SIZE {
            left += 1;
            continue;
        }
        out.push('\n');
        out.push_str(s);
        out.push('\n');
    }
    if left > 0 {
        out.push_str(&format!("\n{left} more match{}; use a narrower term.\n", if left == 1 { "" } else { "es" }));
    }
    if out.is_empty() {
        let mut looked = vec![format!("{rel} (frontmatter and sections)"), sidecar_rel];
        if archived.is_some() {
            looked.push(archive_rel);
        }
        out = format!("Nothing matches {} in {}.\n", terms.join(", "), looked.join(", "));
        if out.len() > OUT_SIZE {
            out = format!("{}\n", clip(&out, OUT_SIZE));
        }
    }
    out
}

pub fn run(args: &[String], io: &mut Io) -> i32 {
    let (mut terms, mut passthrough) = (Vec::new(), Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => {
                io.out(&format!("{}\n", usage()));
                return 0;
            }
            "--target" => {
                passthrough.push(a.clone());
                passthrough.extend(it.next().cloned());
            }
            _ if a.starts_with("--target=") => passthrough.push(a.clone()),
            _ => terms.push(a.clone()),
        }
    }
    if terms.is_empty() {
        io.err(&format!("{}\n", usage()));
        return 1;
    }
    let cwd = io.cwd.to_string_lossy().into_owned();
    let ctx = match crate::architecture_compact::context_for(&passthrough, &cwd, &io.env) {
        Ok(c) => c,
        Err(msg) => {
            io.err(&format!("{msg}\n"));
            return 1;
        }
    };
    let Some(rel) = ctx.architecture_path.clone() else {
        io.out("No ARCHITECTURE.md here. `/platypus document` writes one from the code.\n");
        return 0;
    };
    let path = jsp::resolve(&cwd, &[&rel]);
    let Some(arch) = safe_read(&path) else {
        io.err(&format!("Could not read {rel}.\n"));
        return 1;
    };
    let dir = Path::new(&path).parent().map(Path::to_path_buf).unwrap_or_default();
    io.out(&lookup(&arch, &rel, &dir, &terms));
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir_with(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("platypus-arch-lookup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (p, body) in files {
            let path = dir.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const ARCH: &str = "---\nname: Demo API\ntopology: modular-monolith\napi:\n  errorEnvelope: rfc9457\n---\n\n# Demo API\n\n## Resilience, Concurrency & Transactions\n\nUse idempotency keys on all mutations.\n\n## Observability & Operations\n\nStructured JSON logs.\n";

    #[test]
    fn finds_frontmatter_and_sections() {
        let dir = dir_with("basic", &[]);
        let out = lookup(ARCH, "ARCHITECTURE.md", &dir, &["rfc9457".into(), "resilience".into()]);
        assert!(out.contains("api.errorEnvelope: rfc9457 (ARCHITECTURE.md frontmatter)"), "{out}");
        assert!(out.contains("## Resilience, Concurrency & Transactions\n\nUse idempotency keys on all mutations."), "{out}");
        assert!(!out.contains("Structured JSON logs"), "{out}");
    }

    #[test]
    fn reads_sidecar_and_compacted_archive() {
        let sidecar = r#"{"containers":[{"name":"Billing Worker","boundary":"src/billing","responsibility":"Process Stripe webhooks"}]}"#;
        let compacted = format!("---\nname: Demo API\n---\n\n# Demo API\n\n{MAP_MARKER}\nFull: {ARCHIVE}\n");
        let dir = dir_with("sidecar", &[(SIDECAR, sidecar), (ARCHIVE, ARCH)]);
        let out = lookup(&compacted, "ARCHITECTURE.md", &dir, &["billing".into(), "resilience".into()]);
        assert!(out.contains("Billing Worker (container): src/billing. Process Stripe webhooks (.platypus/architecture.json)"), "{out}");
        assert!(out.contains(&format!("({ARCHIVE}:") ), "{out}");
    }
}
