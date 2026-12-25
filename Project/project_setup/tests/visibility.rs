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
const INSIDE_ADVICE: [&str; 2] = [
    "- Another crate inside the directory uses it, such as `main.rs`, a file in `bin/` or a nested package below `lib.rs`.",
    "Open the item and leave that crate and `pub mod` as they are",
];
const OUTSIDE_ADVICE: &str = "- Code outside the directory uses it through `pub mod`. Open it, let that code name it through the entry and declare the module with a private `mod`, unless the next case needs it `pub`.";
const MOVING_ADVICE: &str = "with `pub use` in the entry of the directory that holds the item's file; narrow-visibility says how the program names it and whether the module stays `pub mod`.";
const REACHABLE: &str = "pub mod lexer;\nmod words;\npub use words::count;\n";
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
    parser(&root);
    write(&root, ENTRY, CLOSED);
    (temp, root)
}

fn with_program(call: &str, module: fn(&Path)) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    example("rust", &root);
    let manifest = fs::read_to_string(root.join(MANIFEST)).unwrap();
    write(&root, MANIFEST, &format!("{manifest}{BINARY}"));
    let sources = fs::read_to_string(root.join(SOURCES)).unwrap();
    let listed = sources.replace("files:\n", "files:\n  main.rs: Program\n");
    write(&root, SOURCES, &listed);
    write(&root, "Project/main.rs", &main(call));
    module(&root);
    let args = ["--key", "RIG", "--language", "rust"].map(str::to_owned);
    assert_eq!(init(&root, &args).unwrap(), 0);
    (temp, root)
}

fn main(call: &str) -> String {
    format!("fn main() {{\n    assert_eq!(portable_example::{call}, 1);\n}}\n")
}

fn app(root: &Path) {
    let library = fs::read_to_string(root.join(LIBRARY)).unwrap();
    write(root, LIBRARY, &format!("pub mod app;\n{library}"));
    let sources = fs::read_to_string(root.join(SOURCES)).unwrap();
    let listed = sources.replace("files:\n", "files:\n  app.rs: Work of the program\n");
    write(root, SOURCES, &listed);
    write(
        root,
        "Project/app.rs",
        "pub fn run() -> usize {\n    1\n}\n",
    );
}

fn parser(root: &Path) {
    let library = fs::read_to_string(root.join(LIBRARY)).unwrap();
    write(root, LIBRARY, &format!("pub mod parser;\n{library}"));
    let sources = fs::read_to_string(root.join(SOURCES)).unwrap();
    let listed = sources.replace("directories:\n", "directories:\n  parser: Read tokens\n");
    write(root, SOURCES, &listed);
    let contract = format!("{CONTRACT}  words.rs: Words of a text\ndirectories: {{}}\n");
    write(root, "Project/parser/architecture.yaml", &contract);
    write(root, ENTRY, REACHABLE);
    write(root, LEXER, PUBLIC);
    write(root, "Project/parser/words.rs", WORDS);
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
    instruction(root, refusal)
}

fn instruction(root: &Path, refusal: &Value) -> String {
    let guide = fs::read_to_string(root.join(text(refusal, "skill"))).unwrap();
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

// INVARIANT: I048
#[test]
fn a_pub_crate_is_left_to_clippy_which_reports_it_in_a_private_module() {
    let (_temp, root) = project();
    write(&root, LEXER, &PUBLIC.replace("pub ", "pub(crate) "));
    let refusal = only(&root);
    assert_eq!(text(&refusal, "rule"), "clippy::redundant_pub_crate");
    assert_eq!(text(&refusal, "path"), LEXER);
    assert_eq!(refusal["line"], 1);
    write(&root, ENTRY, REACHABLE);
    accepted(&root);
    write(&root, ENTRY, CLOSED);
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
fn an_item_a_program_beside_it_uses_is_opened_and_its_module_stays_reachable() {
    let (_temp, root) = with_program("app::run()", app);
    let refusal = only(&root);
    assert_eq!(text(&refusal, "rule"), "unopened-pub");
    assert_eq!(text(&refusal, "path"), "Project/app.rs");
    let guide = guide(&root, &refusal);
    for advice in INSIDE_ADVICE {
        assert!(guide.contains(advice), "{advice}");
    }
    let library = fs::read_to_string(root.join(LIBRARY)).unwrap();
    let opened = library.replace("pub mod app;\n", "pub mod app;\npub use app::run;\n");
    write(&root, LIBRARY, &opened);
    accepted(&root);
}

#[test]
fn an_item_a_program_outside_its_directory_uses_is_named_through_the_entry() {
    let (_temp, root) = with_program("parser::lexer::next_token(\"a\")", parser);
    let (_, found) = lint(&root);
    let mut found = found.iter();
    let refusal = found.find(|finding| text(finding, "rule") == "unopened-pub");
    let guide = guide(&root, refusal.unwrap());
    assert!(guide.contains(OUTSIDE_ADVICE));

    write(
        &root,
        ENTRY,
        &format!("pub use lexer::next_token;\n{REACHABLE}"),
    );
    let refusal = only(&root);
    assert_eq!(text(&refusal, "rule"), "entry-bypass");
    write(
        &root,
        ENTRY,
        &format!("pub use lexer::next_token;\n{CLOSED}"),
    );
    let main = main("parser::next_token(\"a\")");
    write(&root, "Project/main.rs", &main);
    accepted(&root);
}

#[test]
fn a_module_moved_out_of_a_program_is_opened_in_the_entry_of_its_directory() {
    let (_temp, root) = with_program("parser::lexer::next_token(\"a\")", parser);
    let library = fs::read_to_string(root.join(LIBRARY)).unwrap();
    write(&root, LIBRARY, &library.replace("pub mod parser;\n", ""));
    let owned = "mod parser;\nfn main() {\n    parser::lexer::next_token(\"a\");\n}\n";
    write(&root, "Project/main.rs", owned);
    let (_, found) = lint(&root);
    let mut found = found.iter();
    let refusal = found.find(|finding| text(finding, "rule") == "program-root");
    let refusal = refusal.unwrap();
    assert!(text(refusal, "skill").ends_with("/move-into-lib-rs/SKILL.md"));
    assert!(instruction(&root, refusal).contains(MOVING_ADVICE));

    write(&root, LIBRARY, &library);
    write(
        &root,
        ENTRY,
        &format!("pub use lexer::next_token;\n{CLOSED}"),
    );
    let main = main("parser::next_token(\"a\")");
    write(&root, "Project/main.rs", &main);
    accepted(&root);
}
