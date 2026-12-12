//! Foundations: the roadmap every project needs. A full `detect` and
//! `platypus foundations` settle what they can from the project's files,
//! the detector and the deployed site those files name (`site`). An item with no
//! evidence either way is left out.

mod local;
pub(crate) mod registry;
pub(crate) mod site;

#[cfg(test)]
#[path = "foundations/golden.rs"]
mod golden;

use platypus_common::Io;
use std::collections::BTreeMap;

/// Every item, in roadmap order: launch, then paying, then scale. The
/// service rejects a whole upload with an id it doesn't know.
const ITEMS: &[(&str, &str, &str)] = &[
    (
        "secrets-out-of-repo",
        "No secrets in the repository",
        "A key in a tracked file is a key anyone with the code can use.",
    ),
    (
        "https-enforced",
        "HTTPS only",
        "Without HTTPS, anyone on the same wifi can read or change what your visitors see and send.",
    ),
    (
        "certificate-renews",
        "Certificate renewing",
        "An expired certificate takes the whole site down behind a browser warning.",
    ),
    (
        "health-endpoints",
        "Health endpoints",
        "Readiness and liveness checks tell orchestrators when a service is actually up.",
    ),
    (
        "structured-logging",
        "Structured logging",
        "Structured logs let you filter incidents by request ID instead of grepping prose.",
    ),
    (
        "readme-runs",
        "A README that runs",
        "The next person, or agent, starts from the README's commands.",
    ),
    (
        "ci-runs-tests",
        "CI runs the tests",
        "Tests that only run on one laptop stop running.",
    ),
    (
        "real-packages",
        "Only real packages",
        "An agent can invent a package name that someone else then registers.",
    ),
    (
        "dependency-scanning",
        "Dependency scanning",
        "Known holes in old packages get patched only if someone hears about them.",
    ),
    (
        "security-headers",
        "Security headers",
        "A few response headers stop whole classes of attacks, like a response embedded or sniffed in the wrong context.",
    ),
    (
        "email-authentication",
        "Email can't be spoofed",
        "Without SPF and DMARC anyone can send email as your domain, and your own emails land in spam.",
    ),
    (
        "security-txt",
        "A security contact",
        "People who find a hole in your product need a way to tell you first.",
    ),
    (
        "error-tracking",
        "Error tracking",
        "You hear about failures from a dashboard, not from customers leaving.",
    ),
    (
        "reversible-migrations",
        "Reversible migrations",
        "A bad migration you can undo is an incident; one you can't is an outage.",
    ),
    (
        "no-giant-files",
        "No giant files",
        "Files past 1,000 lines are where agents and people make mistakes.",
    ),
    (
        "current-dependencies",
        "Current dependencies",
        "Far-behind packages turn every upgrade into a project.",
    ),
    (
        "infrastructure-as-code",
        "Infrastructure as code",
        "Hosting set up in files can be rebuilt, reviewed and moved.",
    ),
];

/// The registry's two items, only for a git work tree's top: a subfolder's
/// package.json isn't the one its repository installs first.
fn packages(root: &std::path::Path, env: &std::collections::HashMap<String, String>) -> registry::Report {
    if !root.join(".git").exists() {
        return registry::Report::default();
    }
    registry::check(root, env)
}

/// The deployed site's items, only for a git work tree's top: a subfolder
/// can't speak for the site its repository names.
fn outside(
    root: &std::path::Path,
    env: &std::collections::HashMap<String, String>,
    recheck: bool,
) -> site::Items {
    if !root.join(".git").exists() {
        return site::Items::new();
    }
    site::check(root, env, recheck)
}

/// `platypus foundations [path] [--json]`.
pub(crate) fn run(
    args: &[String],
    io: &mut Io,
    _rule_pack: Option<&'static dyn platypus_core::rule_pack::RulePack>,
) -> i32 {
    let mut json = false;
    let mut _quiet = false;
    let mut recheck = false;
    let mut path = None;
    for a in args {
        match a.as_str() {
            "--json" | "-json" => json = true,
            "--quiet" | "--github" => _quiet = true,
            "--recheck" => recheck = true,
            "--help" | "-h" => {
                io.out(USAGE);
                return 0;
            }
            s if s.starts_with('-') => {
                io.err(&format!("Unknown option: {s}\n\n{USAGE}"));
                return 1;
            }
            s if path.is_none() => path = Some(s.to_string()),
            _ => {
                io.err(USAGE);
                return 1;
            }
        }
    }
    let root = io.cwd.join(path.as_deref().unwrap_or("."));
    let Ok(root) = root.canonicalize() else {
        io.err(&format!("No such folder: {}\n", root.display()));
        return 1;
    };
    if !root.is_dir() {
        io.err(&format!("Not a folder: {}\n", root.display()));
        return 1;
    }
    let local = local::scan(&root);
    let mut items: BTreeMap<String, String> = local
        .items
        .iter()
        .map(|(id, s)| (id.to_string(), s.as_str().to_string()))
        .collect();
    if !local.empty {
        for (id, s) in outside(&root, &io.env, recheck) {
            items.insert(id.to_string(), s.to_string());
        }
    }
    let registry = if local.empty {
        registry::Report::default()
    } else {
        packages(&root, &io.env)
    };
    for (id, s) in &registry.items {
        items.insert(id.to_string(), s.to_string());
    }
    let next = ITEMS
        .iter()
        .find(|(id, ..)| items.get(*id).map(String::as_str) == Some("failing"))
        .map(|(id, ..)| *id);
    if json {
        let body = serde_json::json!({ "items": items, "next": next });
        io.out(&format!(
            "{}\n",
            serde_json::to_string_pretty(&body).unwrap_or_default()
        ));
    } else {
        print_roadmap(io, &items, next, &local, &registry);
    }
    0
}

const USAGE: &str = "Usage: platypus foundations [path] [--json] [--recheck]\n\nChecks the production foundations this project's files and its deployed service can show: CI, health endpoints, structured logging, error tracking, reversible migrations, secrets, HTTPS and more. The live endpoint answers are kept for a day; --recheck asks again.\n";

fn print_roadmap(
    io: &mut Io,
    items: &BTreeMap<String, String>,
    next: Option<&str>,
    local: &local::Report,
    registry: &registry::Report,
) {
    if local.empty {
        io.out("Nothing to check yet: this folder has no files. Run it again once the project has some.\n");
        return;
    }
    let state = |id: &str| items.get(id).map(String::as_str);
    let in_place = items.values().filter(|s| *s != "failing").count();
    io.out(&format!(
        "Foundations: {in_place} of {} in place\n",
        items.len()
    ));
    if let Some(id) = next {
        let (_, title, why) = ITEMS.iter().find(|(i, ..)| *i == id).expect("listed item");
        io.out(&format!("\nNext up: {title}\n  {why}\n"));
        if id == "secrets-out-of-repo" {
            for s in local.secrets.iter().take(5) {
                io.out(&format!("  {}:{} ({})\n", s.file, s.line, s.kind));
            }
        }
        if id == "real-packages" {
            for name in registry.missing.iter().take(5) {
                io.out(&format!("  {name} (not on npm)\n"));
            }
        }
        if id == "current-dependencies" {
            for (name, declared, latest) in registry.behind.iter().take(5) {
                io.out(&format!("  {name} {declared} (latest {latest})\n"));
            }
        }
        if id == "no-giant-files" {
            for (f, lines) in local.giant_files.iter().take(5) {
                io.out(&format!("  {f} ({lines} lines)\n"));
            }
        }
        io.out(&format!("  Ask your agent: /platypus foundations {id}\n"));
    } else if !items.is_empty() {
        io.out("\nEverything checked is in place.\n");
    }
    io.out("\n");
    for (id, title, _) in ITEMS {
        if Some(*id) == next {
            continue;
        }
        let line = match state(id) {
            Some("failing") => format!("✗ {title}  ({id})"),
            Some(_) => format!("✓ {title}"),
            None => format!("· {title}  (not checked)"),
        };
        io.out(&format!("{line}\n"));
    }
}
