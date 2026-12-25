use super::{example, initialized, lint, text};
use crate::project_setup::init;
use crate::tests::write;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const ENTRY: &str = "Project/parser/mod.rs";
const LEXER: &str = "Project/parser/lexer.rs";
const SOURCES: &str = "Project/architecture.yaml";
const LIBRARY: &str = "Project/lib.rs";
const MANIFEST: &str = "Project/Cargo.toml";
const BINARY: &str = "\n[[bin]]\nname = \"tool\"\npath = \"main.rs\"\n";
const MAIN: &str = "fn main() {\n    assert_eq!(portable_example::app::run(), 1);\n}\n";
const PROGRAM_ADVICE: [&str; 2] = [
    "- A program of the package, such as `main.rs` or a file in `bin/`, uses it.",
    "Open the item and leave the program and `pub mod` as they are",
];
const CONTRACT: &str = "purpose: Read tokens
files:
  mod.rs: Entry of the parser
  lexer.rs: Tokens of a text
";
const CLOSED: &str = "mod lexer;\nmod words;\npub use words::count;\n";
const PUBLIC: &str = "pub fn next_token(text: &str) -> usize {\n    text.len()\n}\n";
const WORDS: &str = "use super::lexer::next_token;
pub fn count(text: &str) -> usize {
    next_token(text)
}
";
const LOCAL: &str = "pub fn count(text: &str) -> usize {
    next_token(text)
}
pub fn next_token(text: &str) -> usize {
    text.len()
}
";
const SIGNATURE: &str = "pub struct Tree;\npub fn parse() -> Tree {\n    Tree\n}\n";
const METHOD: &str = "pub struct Tree {
    size: usize,
}
impl Tree {
    pub fn parse(text: &str) -> Self {
        Self { size: text.len() }
    }
    pub(in super::super) fn size(&self) -> usize {
        self.size
    }
}
";
const ADVICE: [&str; 5] = [
    "The rule `unopened-pub` reports",
    "Only its own file uses it: remove the modifier.",
    "Other files of its directory in the same crate use it: write `pub(super)`.",
    "In both cases leave the entry `mod.rs` or `lib.rs` as it is.",
    "Open the item in the entry with `pub use file::Item;` and keep its `pub` in three cases, because it already is part of the API: - It is a type or trait in the signature of an opened function",
];

fn project() -> (TempDir, PathBuf) {
    let (temp, root) = initialized("rust");
    let library = root.join("Project/lib.rs");
    let crate_root = fs::read_to_string(&library).unwrap();
    fs::write(&library, format!("pub mod parser;\n{crate_root}")).unwrap();
    let sources = fs::read_to_string(root.join(SOURCES)).unwrap();
    let listed = sources.replace("directories:\n", "directories:\n  parser: Read tokens\n");
    write(&root, SOURCES, &listed);
    let contract = format!("{CONTRACT}  words.rs: Words of a text\ndirectories: {{}}\n");
    write(&root, "Project/parser/architecture.yaml", &contract);
    write(&root, ENTRY, CLOSED);
    write(&root, "Project/parser/words.rs", WORDS);
    (temp, root)
}

fn without_words(root: &Path) {
    fs::remove_file(root.join("Project/parser/words.rs")).unwrap();
    let contract = format!("{CONTRACT}directories: {{}}\n");
    write(root, "Project/parser/architecture.yaml", &contract);
}

fn only(root: &Path) -> Value {
    let (code, mut found) = lint(root);
    assert_eq!(code, Some(1), "{found:?}");
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn refused(root: &Path, name: &str) {
    let refusal = only(root);
    assert_eq!(text(&refusal, "rule"), "unopened-pub");
    assert_eq!(text(&refusal, "path"), LEXER);
    assert_eq!(text(&refusal, "level"), "error");
    let named = text(&refusal, "message").starts_with(&format!("{name} is pub"));
    assert!(named, "{refusal}");
    let guide = guide(root, &refusal);
    for advice in ADVICE {
        assert!(guide.contains(advice), "{advice}");
    }
}

fn guide(root: &Path, refusal: &Value) -> String {
    let skill = text(refusal, "skill");
    assert!(skill.ends_with("/narrow-visibility/SKILL.md"), "{skill}");
    let guide = fs::read_to_string(root.join(skill)).unwrap();
    guide.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn accepted(root: &Path) {
    assert_eq!(lint(root), (Some(0), Vec::new()));
}

// INVARIANT: I045
#[test]
fn a_new_project_repairs_an_unopened_pub_by_the_skill_the_refusal_names() {
    let (_temp, root) = project();
    write(&root, LEXER, PUBLIC);
    refused(&root, "next_token");
    write(&root, LEXER, &PUBLIC.replace("pub ", "pub(super) "));
    accepted(&root);

    without_words(&root);
    write(&root, ENTRY, "mod lexer;\npub use lexer::count;\n");
    write(&root, LEXER, LOCAL);
    refused(&root, "next_token");
    write(&root, LEXER, &LOCAL.replace("pub fn next", "fn next"));
    accepted(&root);

    write(&root, ENTRY, "mod lexer;\npub use lexer::parse;\n");
    write(&root, LEXER, SIGNATURE);
    refused(&root, "Tree");
    write(&root, ENTRY, "mod lexer;\npub use lexer::{Tree, parse};\n");
    accepted(&root);
}

// INVARIANT: I046
#[test]
fn a_needless_pub_crate_is_reported_by_clippy_alone() {
    let (_temp, root) = project();
    write(&root, LEXER, &PUBLIC.replace("pub ", "pub(crate) "));
    let refusal = only(&root);
    assert_eq!(text(&refusal, "rule"), "clippy::redundant_pub_crate");
    assert_eq!(text(&refusal, "path"), LEXER);
    assert_eq!(refusal["line"], 1);
    write(&root, LEXER, &PUBLIC.replace("pub ", "pub(super) "));
    accepted(&root);
}

#[test]
fn a_skill_of_a_refused_visibility_does_not_advise_a_path() {
    let (_temp, root) = project();
    without_words(&root);
    write(&root, ENTRY, "mod lexer;\npub use lexer::Tree;\n");
    write(&root, LEXER, METHOD);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    for rule in ["super-super-reach", "unopened-pub"] {
        let refusal = found.iter().find(|finding| text(finding, "rule") == rule);
        let skill = text(refusal.expect(rule), "skill");
        let guide = fs::read_to_string(root.join(skill)).unwrap();
        assert!(guide.contains("narrow-visibility"), "{skill}");
        assert!(!guide.contains("pub(in crate"), "{skill}");
    }
    write(&root, LEXER, &METHOD.replace("pub(in super::super)", "pub"));
    accepted(&root);
}

#[test]
fn an_item_a_program_uses_is_opened_and_its_module_stays_reachable() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    example("rust", &root);
    let manifest = fs::read_to_string(root.join(MANIFEST)).unwrap();
    write(&root, MANIFEST, &format!("{manifest}{BINARY}"));
    let sources = fs::read_to_string(root.join(SOURCES)).unwrap();
    let listed = "files:\n  main.rs: Program\n  app.rs: Work of the program\n";
    write(&root, SOURCES, &sources.replace("files:\n", listed));
    write(
        &root,
        "Project/app.rs",
        "pub fn run() -> usize {\n    1\n}\n",
    );
    write(&root, "Project/main.rs", MAIN);
    let library = fs::read_to_string(root.join(LIBRARY)).unwrap();
    write(&root, LIBRARY, &format!("pub mod app;\n{library}"));
    let args = ["--key", "RIG", "--language", "rust"].map(str::to_owned);
    assert_eq!(init(&root, &args).unwrap(), 0);
    let refusal = only(&root);
    assert_eq!(text(&refusal, "rule"), "unopened-pub");
    assert_eq!(text(&refusal, "path"), "Project/app.rs");
    let guide = guide(&root, &refusal);
    for advice in PROGRAM_ADVICE {
        assert!(guide.contains(advice), "{advice}");
    }
    let opened = format!("pub mod app;\npub use app::run;\n{library}");
    write(&root, LIBRARY, &opened);
    accepted(&root);
}
