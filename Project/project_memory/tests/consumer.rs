use crate::shared::testing::tests::{FAIL, commit_identity, git, invoke, memory, project};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const CHECKS: &str = "- id: ledger\n  kind: ledger\n  skill: guides/repair/SKILL.md\n";
pub const LEDGER: &[&str] = &["check", "--only", "ledger"];
const HEADINGS: [&str; 3] = ["Decision", "Reasons", "Alternatives"];
const CARD: &str = "## Goal\n\nLocate avoidable delays.\n\n## Criteria\n\n### AC1. Show which check takes the time\n\n| Given | When | Then |\n| --- | --- | --- |\n| a slow check | the gate runs | its time is shown |\n\n## Out of scope\n\nSpeeding the checks up.\n";

pub fn card(root: &Path, place: &str, preamble: &str) -> PathBuf {
    let path = root.join(place);
    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = format!("# {name} — Explain slow checks\n\n{preamble}\n\n{CARD}");
    fs::write(&path, text).unwrap();
    path
}

pub fn decision(source: &str) -> String {
    format!("| [D001](Decisions/001.md) | Choice | [code](../{source}) |\n")
}

pub fn detail(id: &str, headings: &[&str]) -> String {
    let sections: Vec<String> = headings
        .iter()
        .map(|heading| format!("## {heading}\n\nText."))
        .collect();
    format!("# {id}\n\n{}", sections.join("\n\n"))
}

pub fn append(path: &Path, text: &str) {
    let current = fs::read_to_string(path).unwrap();
    fs::write(path, format!("{current}{text}")).unwrap();
}

pub fn edit(path: &Path, before: &str, after: &str) {
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains(before), "{before}: {text}");
    fs::write(path, text.replace(before, after)).unwrap();
}

pub fn consumer() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, FAIL, CHECKS);
    memory(&root);
    (temp, root)
}

pub fn record(root: &Path, source: &str) {
    let notes = root.join("notes");
    append(&notes.join("Decisions.md"), &decision(source));
    fs::write(notes.join("Decisions/001.md"), detail("D001", &HEADINGS)).unwrap();
}

pub fn accepts(root: &Path) {
    let checked = invoke(root, LEDGER);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
}

pub fn rejects(root: &Path, args: &[&str], diagnostic: &str) {
    let result = invoke(root, args);
    assert_eq!(result.code, Some(2), "{}", result.output());
    assert!(result.stderr.contains(diagnostic), "{}", result.stderr);
}

pub fn committed() -> (TempDir, PathBuf) {
    let (temp, root) = consumer();
    record(&root, "src/lib.rs");
    let source = "// DECISION: D001\nfn example() {}";
    fs::write(root.join("src/lib.rs"), source).unwrap();
    git(&root, &["init", "-q"]);
    commit_identity(&root);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "baseline"]);
    accepts(&root);
    (temp, root)
}
