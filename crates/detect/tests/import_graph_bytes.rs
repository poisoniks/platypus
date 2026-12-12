use platypus_detect::file_system::build_import_graph_reporting;

#[test]
fn import_graph_accepts_non_utf8_bytes_and_preserves_read_errors() {
    let root = std::env::temp_dir().join(format!("platypus-import-bytes-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let entry = root.join("index.ts").to_string_lossy().into_owned();
    let repo = root.join("repo.ts").to_string_lossy().into_owned();
    let missing = root.join("missing.ts").to_string_lossy().into_owned();
    std::fs::write(
        &entry,
        b"// Caf\xe9\nimport { load } from './repo';\n",
    )
    .unwrap();
    std::fs::write(&repo, "export function load() { return 1; }\n").unwrap();
    let mut errors = Vec::new();
    let graph = build_import_graph_reporting(
        &[entry.clone(), repo.clone(), missing.clone()],
        &mut |path, error| errors.push((path.to_string(), error.kind())),
    );
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(graph, vec![(entry, vec![repo.clone()]), (repo, vec![])]);
    assert_eq!(errors, vec![(missing, std::io::ErrorKind::NotFound)]);
}
