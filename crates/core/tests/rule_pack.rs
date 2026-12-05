//! Rule-pack registration and text hook tests.

use impeccable_core::findings::{finding_for, Finding};
use impeccable_core::registry::{get_antipattern, Antipattern};
use impeccable_core::rule_pack::{install, RulePack, RulePackSet};

const MARKER: &str = "TODO(pack)";

static ROWS: &[Antipattern] = &[Antipattern {
    id: "testpack/todo-marker",
    category: "quality",
    scopes: None,
    severity: Some("warning"),
    name: "Unfinished marker",
    description: "Source still carries a TODO marker from drafting.",
    skill_section: None,
    skill_guideline: None,
}];

#[derive(Debug)]
struct TestPack;

static PACK: TestPack = TestPack;

impl RulePack for TestPack {
    fn registry(&self) -> &'static [Antipattern] {
        ROWS
    }

    fn check_text(&self, content: &str, file_path: &str, _ext: &str) -> Vec<Finding> {
        content
            .lines()
            .enumerate()
            .filter(|(_, line)| line.contains(MARKER))
            .map(|(i, _)| finding_for(&ROWS[0], file_path, MARKER, (i + 1) as f64))
            .collect()
    }
}

#[test]
fn rule_pack_registers_rows_and_runs_text_hook() {
    install(&PACK);
    let set = RulePackSet {
        rule_pack: Some(&PACK),
    };
    set.install();

    let row = get_antipattern("testpack/todo-marker").unwrap();
    assert_eq!(row.name, "Unfinished marker");

    let findings = PACK.check_text("ok\n// TODO(pack) fix\n", "src/app.ts", ".ts");
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].antipattern, "testpack/todo-marker");
    assert_eq!(findings[0].line, 2.0);
}
