//! Rule-pack extension point tests.

use platypus_core::findings::{finding_for, Finding};
use platypus_core::registry::Antipattern;
use platypus_core::rule_pack::RulePack;
use platypus_detect::detect_text::{detect_text, TextOptions};

const MARKER: &str = "TODO(pack)";

static ROWS: &[Antipattern] = &[Antipattern {
    id: "testpack/todo-marker",
    category: "quality",
    scopes: None,
    severity: Some("warning"),
    name: "Unfinished code marker",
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
    fn check_text(&self, content: &str, file_path: &str, ext: &str) -> Vec<Finding> {
        assert!(ext.is_empty() || ext.starts_with('.'), "ext = {ext:?}");
        content
            .split('\n')
            .enumerate()
            .filter(|(_, line)| line.contains(MARKER))
            .map(|(i, line)| finding_for(&ROWS[0], file_path, line.trim(), (i + 1) as f64))
            .collect()
    }
}

const SOURCE: &str = "export async function load(db: any, id: string) {\n  return db.query(`SELECT * FROM t WHERE id = ${id}`);\n}\nexport const note = \"TODO(pack) write the migration\";\n";

fn scan(rule_pack: Option<&'static dyn RulePack>) -> Vec<Finding> {
    detect_text(
        SOURCE,
        "/app/repo.ts",
        &TextOptions {
            inline_ignores: true,
            rule_pack,
            ..Default::default()
        },
    )
}

#[test]
fn text_hook_fires_and_no_pack_is_unchanged() {
    let built_in = scan(None);
    assert!(
        !built_in.is_empty(),
        "the fixture must trip a built-in rule"
    );
    assert!(built_in
        .iter()
        .all(|f| !f.antipattern.starts_with("testpack/")));

    platypus_core::rule_pack::install(&PACK);
    let with_pack = scan(Some(&PACK));

    assert_eq!(&with_pack[..built_in.len()], &built_in[..]);

    let extra = &with_pack[built_in.len()..];
    assert_eq!(extra.len(), 1);
    assert_eq!(extra[0].antipattern, "testpack/todo-marker");
    assert_eq!(extra[0].name, "Unfinished code marker");
    assert_eq!(extra[0].severity, "warning");
    assert_eq!(extra[0].category.as_deref(), Some("quality"));
    assert_eq!(extra[0].file, "/app/repo.ts");
    assert_eq!(extra[0].line, 4.0);

    let json = serde_json::to_string(&extra[0]).unwrap();
    assert!(
        json.starts_with("{\"antipattern\":\"testpack/todo-marker\""),
        "{json}"
    );
}

#[test]
fn pack_findings_are_waivable_inline() {
    platypus_core::rule_pack::install(&PACK);
    let source = format!(
        "// platypus-disable-next-line testpack/todo-marker\nconst note = \"{MARKER} later\";\n"
    );
    let waived = detect_text(
        &source,
        "/app/copy.ts",
        &TextOptions {
            inline_ignores: true,
            rule_pack: Some(&PACK),
            ..Default::default()
        },
    );
    assert!(waived.is_empty(), "{waived:?}");

    let unwaived = detect_text(
        &source,
        "/app/copy.ts",
        &TextOptions {
            inline_ignores: false,
            rule_pack: Some(&PACK),
            ..Default::default()
        },
    );
    assert_eq!(unwaived.len(), 1);
    assert_eq!(unwaived[0].antipattern, "testpack/todo-marker");
}
