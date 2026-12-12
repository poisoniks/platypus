//! Exercise the same router downstream binaries call, with and without hooks.
use platypus::{run, InstalledPack};
use platypus_common::Io;
use platypus_core::{
    findings::{finding_for, Finding},
    registry::Antipattern,
    rule_pack::RulePack,
};
use std::{collections::HashMap, fs, path::PathBuf};

const fn row(id: &'static str) -> Antipattern {
    Antipattern {
        id,
        category: "quality",
        scopes: None,
        severity: Some("warning"),
        name: "Test marker",
        description: "Test marker",
        skill_section: None,
        skill_guideline: None,
    }
}
static ROWS: &[Antipattern] = &[row("testcli/source")];

#[derive(Debug)]
struct Pack;
static PACK: Pack = Pack;
impl RulePack for Pack {
    fn registry(&self) -> &'static [Antipattern] {
        ROWS
    }
    fn check_text(&self, content: &str, path: &str, _: &str) -> Vec<Finding> {
        content
            .lines()
            .enumerate()
            .flat_map(|(i, line)| {
                ["PACK_MARKER", "PACK_ADDED"]
                    .into_iter()
                    .filter(move |m| line.contains(m))
                    .map(move |m| finding_for(&ROWS[0], path, m, (i + 1) as f64))
            })
            .collect()
    }
}
fn installed() -> InstalledPack {
    InstalledPack {
        rule_pack: Some(&PACK),
    }
}
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "cli-pack-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("SYSTEM.md"), "# System\n").unwrap();
        fs::write(path.join("app.ts"), "const title = 'PACK_MARKER';").unwrap();
        Self(path)
    }
    fn run(&self, args: &[&str], input: &str, pack: InstalledPack) -> (i32, String) {
        let (mut io, captured) = Io::captured(
            input,
            self.0.clone(),
            HashMap::from([("HOME".into(), self.0.display().to_string())]),
        );
        let code = run(
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            &mut io,
            pack,
        );
        drop(io);
        let output = format!(
            "{}{}",
            String::from_utf8_lossy(&captured.stdout.borrow()),
            String::from_utf8_lossy(&captured.stderr.borrow())
        );
        (code, output)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn cli_file_paths_compose_hooks_and_none_stays_empty() {
    let f = Fixture::new();
    for verb in ["detect", ""] {
        let args = if verb.is_empty() {
            vec!["app.ts", "--json", "--no-config"]
        } else {
            vec![verb, "app.ts", "--json", "--no-config"]
        };
        let baseline = f.run(&args, "", InstalledPack::NONE);
        let output = f.run(&args, "", installed());
        assert!(output.1.contains("testcli/source"), "{output:?}");
        assert!(!baseline.1.contains("testcli/"), "{baseline:?}");
        assert_eq!(baseline, f.run(&args, "", InstalledPack::NONE));
    }
}

#[test]
fn cli_hooks_receive_source_hooks() {
    let f = Fixture::new();
    fs::create_dir_all(f.0.join(".platypus")).unwrap();
    fs::write(
        f.0.join(".platypus/config.json"),
        r#"{"hook":{"perEditRules":"all"}}"#,
    )
    .unwrap();
    for verb in ["hook", "hook-before-edit"] {
        let event = serde_json::json!({
            "session_id": format!("{verb}-app"), "cwd": f.0,
            "hook_event_name": "PostToolUse", "tool_name": "Write",
            "tool_input": {"file_path": f.0.join("app.ts"), "content": fs::read_to_string(f.0.join("app.ts")).unwrap()}
        })
        .to_string();
        let baseline = f.run(&[verb], &event, InstalledPack::NONE);
        let output = f.run(&[verb], &event, installed());
        assert!(!baseline.1.contains("testcli/source"), "{baseline:?}");
        assert!(output.1.contains("testcli/source"), "{verb}: {output:?}");
    }
}

#[test]
fn cli_stop_pass_reports_only_pack_findings_the_session_added() {
    let f = Fixture::new();
    fs::write(f.0.join("package.json"), "{}").unwrap();
    let file = f.0.join("app.ts");
    let before = "const title = 'PACK_MARKER';\n";
    let after = format!("{before}const added = 'PACK_ADDED';\n");
    for (session, pack) in [("none", InstalledPack::NONE), ("pack", installed())] {
        fs::write(&file, &after).unwrap();
        let edit = serde_json::json!({
            "session_id": session, "cwd": f.0, "hook_event_name": "PostToolUse",
            "tool_name": "Edit",
            "tool_input": {"file_path": file, "old_string": before, "new_string": after},
            "tool_response": {"filePath": file, "originalFile": before, "oldString": before,
                "newString": after, "replaceAll": false, "userModified": false},
        })
        .to_string();
        f.run(&["hook"], &edit, pack);
        let stop = serde_json::json!({
            "session_id": session, "cwd": f.0, "hook_event_name": "Stop", "stop_hook_active": false,
        })
        .to_string();
        let output = f.run(&["hook"], &stop, pack).1;
        if session == "none" {
            assert!(!output.contains("testcli/"), "{output}");
        } else {
            assert!(
                output.contains("L2 [testcli/source]"),
                "the added finding is reported: {output}"
            );
            assert!(!output.contains("[attribution unknown]"), "{output}");
            assert!(
                !output.contains("L1 [testcli/source]"),
                "the finding the file already had stays hidden: {output}"
            );
        }
    }
}
