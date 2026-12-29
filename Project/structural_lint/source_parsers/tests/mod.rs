use std::path::{Path, PathBuf};

const UNCHECKED: [&str; 8] = [
    ".kind()",
    "Node::kind",
    "child_by_field_name",
    "kind_id",
    "grammar_name(",
    "field_name_for",
    "NodeName(",
    "FieldName(",
];
const OWNERS: [&str; 3] = [
    "structural_lint/source_parsers/grammar_names",
    "structural_lint/source_parsers/tree-sitter-rust",
    "structural_lint/source_parsers/tests",
];
const TYPED_KINDS: [&str; 7] = [
    "structural_lint/architecture/rust_semantics/",
    "system_access/atomic_files/replaced_file.rs",
    "command_runner/sandbox/program_run.rs",
    "command_runner/jobs/streams.rs",
    "system_access/fs_with_context/path_errors.rs",
    "system_access/fs_with_context/tests/mod.rs",
    "structural_lint/tests/lost_file_errors.rs",
];

// DECISION: D279
#[test]
fn node_and_field_names_are_read_only_through_the_checked_types() {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for file in sources(project) {
        let relative = file.strip_prefix(project).unwrap().to_str().unwrap();
        let typed = TYPED_KINDS.iter().any(|place| relative.starts_with(place));
        let text = std::fs::read_to_string(&file).unwrap();
        for (index, line) in text.lines().enumerate() {
            let around = UNCHECKED
                .iter()
                .filter(|form| !(typed && **form == ".kind()"))
                .any(|form| line.contains(form));
            if around {
                found.push(format!("{relative}:{}: {}", index + 1, line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "read node and field names with node_name(), field() and fields(), written with node! and field!: {found:#?}"
    );
}

fn sources(directory: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let skipped = path.ends_with("target") || OWNERS.iter().any(|owner| path.ends_with(owner));
        if skipped {
            continue;
        }
        let nested = path.is_dir();
        if nested {
            found.extend(sources(&path));
            continue;
        }
        let rust = path.extension().is_some_and(|extension| extension == "rs");
        if rust {
            found.push(path);
        }
    }
    found
}
