// DECISION: D239
use super::consumer::parsed;
use crate::tests::{FAIL, GATE, REPAIR, invoke, project, write};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const MANIFEST: &str = "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const THRESHOLDS: &str = include_str!("../../clippy.toml");
const RUST: &str = "rustflags: []\nmanifest: Cargo.toml\n";
const JUSTIFIED: &str = "- id: allow-justification
  kind: allow-justification
  target: file
  include: [src/**]
  level: error
  extensions: [.rs]
  warning_skill: guides/repair/SKILL.md
  error_skill: guides/repair/SKILL.md
";
const FLAWED: &str = "pub fn narrow(value: u64) -> u32 {
    let unused = 1;
    value as u32
}
pub fn parse(text: &str) -> u32 {
    text.parse().unwrap()
}
";
const GUIDES: [(&str, &str); 3] = [
    (
        "clippy::as_conversions",
        "guides/convert-without-as/SKILL.md",
    ),
    ("clippy::unwrap_used", "guides/handle-panic/SKILL.md"),
    ("unused_variables", REPAIR),
];
const FIXED: &str = "pub fn narrow(value: u64) -> Option<u32> {
    u32::try_from(value).ok()
}
";
const NARROWING: &str = "pub fn narrow(value: u64) -> u32 {
    value as u32
}
";
const UNUSED: &str = "fn main() {
    let unused = 1;
}
";
const EXPECTATION: &str = "#![expect(clippy::as_conversions)]\n";
const EXCEPTION: &str = "// DECISION: D001 allow-justification\n";
const DIVISION: &str = "pub fn half(value: u64) -> u64 {
    value / 2
}
";
const DENIED: &str = "\n[lints.clippy]\ninteger_division = \"deny\"\n";
const HIDDEN: &str = "mod inner {
    pub(crate) fn hidden() -> u8 {
        1
    }
}
pub fn shown() -> u8 {
    inner::hidden()
}
";
const OPEN: &str = "pub mod open {
    pub(crate) fn also() -> u8 {
        2
    }
}
pub fn shown() -> u8 {
    open::also()
}
";
const PROGRAM: &str = "mod inner {
    pub(crate) fn hidden() -> u8 {
        1
    }
}
pub mod open {
    pub(crate) fn also() -> u8 {
        2
    }
}
fn main() {
    assert_eq!(inner::hidden() + open::also(), 3);
}
";

const DEPENDENT: &str = "fn main() {
    let unused = probe::narrow(1);
}
";
const ROOTED: &str = "mod parser;
pub fn size(text: &str) -> usize {
    parser::parse(text).size
}
";
const ENTRY: &str = "mod lexer;
pub use lexer::{Tree, parse};
";
const LEXER: &str = "pub struct Tree {
    pub size: usize,
}
pub fn parse(text: &str) -> Tree {
    spare(text)
}
pub fn spare(text: &str) -> Tree {
    let Kind::First = Kind::First;
    Tree { size: text.len() }
}
pub enum Kind {
    First,
}
";
const DENIED_IMPORT: &str = "\n[lints.rust]\nunused_imports = \"deny\"\n";
const SILENT: &str = "\n[lints.rust]\nwarnings = \"allow\"\n";
const BESIDE: &str = "mod words;
pub fn count(text: &str) -> usize {
    words::count(text)
}
";
const WORDS: &str = "pub(super) fn count(text: &str) -> usize {
    text.split(char::is_whitespace).count()
}
";

const LIMITED: &str = "mod limits;
pub fn all() -> u8 {
    limits::ONE + limits::TWO + limits::three()
}
";
const LIMITED_PROGRAM: &str = "mod limits;
fn main() {
    assert_eq!(limits::ONE + limits::TWO + limits::three(), 3);
}
";
const MACROS: &str = "macro_rules! constant {
    ($seen:vis $name:ident) => {
        $seen const $name: u8 = 1;
    };
}
macro_rules! function {
    ($seen:vis $name:ident) => {
        $seen fn $name() -> u8 {
            1
        }
    };
}
";
const CALLS: &str = "constant!(pub(super) ONE);
pub(super) const TWO: u8 = 1;
function!(pub(super) three);
";
const CRATE_WIDE: [(&str, &str, &[&str]); 6] = [
    ("super) ONE", "crate) ONE", &["3"]),
    ("super) three", "crate) three", &["8"]),
    (
        "super) const TWO: u8 = 1;\nfunction!(pub(super",
        "crate) const TWO: u8 = 1;\nfunction!(pub(crate",
        &["14", "8"],
    ),
    (
        "super) ONE);\npub(super",
        "crate) ONE);\npub(crate",
        &["14", "3"],
    ),
    ("super", "crate", &["14", "3", "8"]),
    (
        "constant!(pub(super) ONE);\npub(super) const TWO: u8 = 1;",
        "pub(crate) const ONE: u8 = 1;\nconstant!(pub(super) TWO);",
        &["13"],
    ),
];
const LEVEL: &str = "#![deny(clippy::redundant_pub_crate)]\n";

fn rust_project(sources: &[(&str, &str)]) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, FAIL, GATE);
    let lint = root.join("lint.yaml");
    let rules = fs::read_to_string(&lint).unwrap() + JUSTIFIED;
    fs::write(lint, rules).unwrap();
    write(&root, ".agentrig/rust.yaml", RUST);
    write(&root, "Cargo.toml", MANIFEST);
    write(&root, "clippy.toml", THRESHOLDS);
    for (path, text) in sources {
        write(&root, path, text);
    }
    (temp, root)
}

fn lint(root: &Path) -> (Option<i32>, Vec<Value>) {
    let result = invoke(root, &["lint", "--json"]);
    (result.code, parsed(&result))
}

fn located(found: &[Value]) -> Vec<String> {
    let place = |item: &Value| {
        let rule = item["rule"].as_str().unwrap();
        let path = item["path"].as_str().unwrap();
        let line = item["line"].as_u64();
        let line = line.map_or_else(String::new, |line| format!(":{line}"));
        format!("{rule} {path}{line}")
    };
    let mut places: Vec<String> = found.iter().map(place).collect();
    places.sort();
    places
}

fn configured(found: &[Value]) -> bool {
    let skill = |item: &Value| item["skill"].as_str().unwrap().ends_with(REPAIR);
    found.iter().all(skill)
}

// DECISION: D240
#[test]
fn lint_reports_each_clippy_message_as_an_error_with_the_skill_that_repairs_it() {
    let (_temp, root) = rust_project(&[("src/lib.rs", FLAWED)]);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    let expected = [
        "clippy::as_conversions src/lib.rs:3",
        "clippy::unwrap_used src/lib.rs:6",
        "unused_variables src/lib.rs:2",
    ];
    assert_eq!(located(&found), expected);
    let guided = found.iter().all(|item| {
        let rule = item["rule"].as_str().unwrap();
        let skill = item["skill"].as_str().unwrap();
        let guide = GUIDES.iter().find(|(listed, _)| *listed == rule);
        let named = guide.is_some_and(|(_, guide)| skill.ends_with(guide));
        item["level"] == "error" && named
    });
    assert!(guided, "{found:?}");
    write(&root, "src/lib.rs", FIXED);
    assert_eq!(lint(&root), (Some(0), Vec::new()));
}

#[test]
fn clippy_checks_the_binaries_and_examples_but_not_the_tests() {
    let sources = [
        ("src/lib.rs", FIXED),
        ("src/main.rs", UNUSED),
        ("examples/demo.rs", UNUSED),
        ("tests/outside.rs", NARROWING),
    ];
    let (_temp, root) = rust_project(&sources);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    let expected = [
        "unused_variables examples/demo.rs:2",
        "unused_variables src/main.rs:2",
    ];
    assert_eq!(located(&found), expected);
}

#[test]
fn a_package_without_a_library_is_checked_through_its_binaries() {
    let (_temp, root) = rust_project(&[("src/main.rs", UNUSED)]);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    assert_eq!(located(&found), ["unused_variables src/main.rs:2"]);
}

#[test]
fn lint_names_why_clippy_could_not_check_the_project() {
    let (_temp, root) = rust_project(&[("src/lib.rs", FIXED)]);
    let missing = RUST.replace("Cargo.toml", "missing/Cargo.toml");
    write(&root, ".agentrig/rust.yaml", &missing);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    assert_eq!(located(&found), ["clippy missing/Cargo.toml"]);
    let cause = found[0]["message"].as_str().unwrap();
    assert!(cause.contains("does not exist"), "{cause}");
    assert!(configured(&found), "{found:?}");
    write(&root, ".agentrig/rust.yaml", RUST);
    write(&root, "src/lib.rs", "pub fn broken( {\n");
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    let places = located(&found);
    let unparsed = places
        .iter()
        .any(|place| place.starts_with("clippy src/lib.rs:"));
    assert!(unparsed && configured(&found), "{found:?}");
}

#[test]
fn a_clippy_suppression_passes_only_with_its_decision_reference() {
    let suppressed = format!("{EXPECTATION}{NARROWING}");
    let (_temp, root) = rust_project(&[("src/lib.rs", &suppressed)]);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    assert_eq!(located(&found), ["allow-justification src/lib.rs:1"]);
    write(&root, "src/lib.rs", &format!("{EXCEPTION}{suppressed}"));
    assert_eq!(lint(&root), (Some(0), Vec::new()));
}

#[test]
fn a_pub_crate_item_inside_a_hidden_module_is_reported_with_the_skill_that_replaces_it() {
    let (_temp, root) = rust_project(&[("src/lib.rs", HIDDEN)]);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    assert_eq!(
        located(&found),
        ["clippy::redundant_pub_crate src/lib.rs:2"]
    );
    let skill = found[0]["skill"].as_str().unwrap();
    assert!(skill.ends_with("guides/use-plain-pub/SKILL.md"), "{skill}");
    write(&root, "src/lib.rs", &HIDDEN.replace("pub(crate)", "pub"));
    assert_eq!(lint(&root), (Some(0), Vec::new()));
}

#[test]
fn pub_crate_stays_where_a_module_is_visible_and_is_reported_in_a_program_by_the_same_rule() {
    let (_temp, root) = rust_project(&[("src/lib.rs", OPEN), ("src/main.rs", PROGRAM)]);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    assert_eq!(
        located(&found),
        ["clippy::redundant_pub_crate src/main.rs:2"]
    );
}

#[test]
fn a_lint_the_manifest_denies_is_reported_beyond_the_profile() {
    let (_temp, root) = rust_project(&[("src/lib.rs", DIVISION)]);
    assert_eq!(lint(&root), (Some(0), Vec::new()));
    write(&root, "Cargo.toml", &format!("{MANIFEST}{DENIED}"));
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    assert_eq!(located(&found), ["clippy::integer_division src/lib.rs:2"]);
    assert!(configured(&found), "{found:?}");
}

#[test]
fn a_finding_in_a_library_does_not_hide_those_of_the_program_that_uses_it() {
    let (_temp, root) = rust_project(&[("src/lib.rs", NARROWING), ("src/main.rs", DEPENDENT)]);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    let expected = [
        "clippy::as_conversions src/lib.rs:2",
        "unused_variables src/main.rs:2",
    ];
    assert_eq!(located(&found), expected);
}

#[test]
fn a_finding_in_a_file_of_both_the_library_and_the_program_is_reported_once() {
    let library = format!("pub mod narrowing;\n{FIXED}");
    let program = "mod narrowing;
fn main() {
    let width = narrowing::narrow(1);
    assert_eq!(probe::narrow(1), Some(width));
}
";
    let sources = [
        ("src/lib.rs", library.as_str()),
        ("src/narrowing.rs", NARROWING),
        ("src/main.rs", program),
    ];
    let (_temp, root) = rust_project(&sources);
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    let expected = ["clippy::as_conversions src/narrowing.rs:2"];
    assert_eq!(located(&found), expected);
}

// DECISION: D302
#[test]
fn pub_super_beside_the_crate_root_is_accepted_and_pub_crate_there_is_reported() {
    let (_temp, root) = rust_project(&[("src/lib.rs", BESIDE), ("src/words.rs", WORDS)]);
    assert_eq!(lint(&root), (Some(0), Vec::new()));
    write(&root, "src/words.rs", &WORDS.replace("super", "crate"));
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    let expected = ["clippy::redundant_pub_crate src/words.rs:1"];
    assert_eq!(located(&found), expected);
}

// INVARIANT: I063
#[test]
fn pub_super_given_to_a_macro_beside_the_crate_root_is_accepted_and_pub_crate_is_reported() {
    let limits = format!("{MACROS}{CALLS}");
    for (crate_root, text) in [("src/lib.rs", LIMITED), ("src/main.rs", LIMITED_PROGRAM)] {
        let (_temp, root) = rust_project(&[(crate_root, text), ("src/limits.rs", &limits)]);
        assert_eq!(lint(&root), (Some(0), Vec::new()), "{crate_root}");
        for (within, wide, lines) in CRATE_WIDE {
            write(&root, "src/limits.rs", &limits.replace(within, wide));
            let (code, found) = lint(&root);
            assert_eq!(code, Some(1), "{crate_root} {wide} {found:?}");
            let place = |line| format!("clippy::redundant_pub_crate src/limits.rs:{line}");
            let expected: Vec<String> = lines.iter().map(place).collect();
            assert_eq!(located(&found), expected, "{crate_root} {wide}");
        }
    }
}

// DECISION: D302
#[test]
fn pub_super_given_to_a_macro_of_the_crate_root_is_accepted_and_pub_crate_is_reported() {
    let library = format!("{MACROS}{LIMITED}");
    let (_temp, root) = rust_project(&[("src/lib.rs", &library), ("src/limits.rs", CALLS)]);
    assert_eq!(lint(&root), (Some(0), Vec::new()));
    write(&root, "src/limits.rs", &CALLS.replace("super", "crate"));
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    let expected = [
        "clippy::redundant_pub_crate src/lib.rs:3",
        "clippy::redundant_pub_crate src/lib.rs:8",
        "clippy::redundant_pub_crate src/limits.rs:2",
    ];
    assert_eq!(located(&found), expected);
}

// DECISION: D302
#[test]
fn a_source_that_denies_the_lint_itself_gets_the_same_answers_beside_the_crate_root() {
    let beside = format!("{LEVEL}{BESIDE}");
    let (_temp, root) = rust_project(&[("src/lib.rs", &beside), ("src/words.rs", WORDS)]);
    assert_eq!(lint(&root), (Some(0), Vec::new()));
    write(&root, "src/words.rs", &WORDS.replace("super", "crate"));
    let (code, found) = lint(&root);
    assert_eq!(code, Some(1), "{found:?}");
    let expected = ["clippy::redundant_pub_crate src/words.rs:1"];
    assert_eq!(located(&found), expected);
}

// DECISION: D302
#[test]
fn an_entry_may_open_a_type_nobody_names_but_not_an_unused_function_or_a_private_import() {
    let sources = [
        ("src/lib.rs", ROOTED),
        ("src/parser/mod.rs", ENTRY),
        ("src/parser/lexer.rs", LEXER),
    ];
    let (_temp, root) = rust_project(&sources);
    assert_eq!(lint(&root), (Some(0), Vec::new()));
    let unneeded = [
        ENTRY.replace("Tree, parse", "Tree, parse, spare"),
        ENTRY.replace("Tree, parse", "parse") + "use lexer::Tree;\n",
        ENTRY.to_owned() + "pub use lexer::Kind::First;\n",
        ENTRY.to_owned() + "pub use std::collections::HashMap;\n",
        ENTRY.replace("pub use lexer", "pub use crate::parser::lexer"),
    ];
    for entry in unneeded {
        write(&root, "src/parser/mod.rs", &entry);
        let (code, found) = lint(&root);
        assert_eq!(code, Some(1), "{entry} {found:?}");
        let rules: Vec<&Value> = found.iter().map(|item| &item["rule"]).collect();
        assert_eq!(rules, ["unused_imports"], "{entry}");
    }
}

// DECISION: D302
#[test]
fn a_type_with_a_name_in_capitals_may_be_opened_even_when_the_manifest_denies_unused_imports() {
    let entry = ENTRY.replace("Tree", "DB");
    let lexer = LEXER.replace("Tree", "DB");
    let sources = [
        ("src/lib.rs", ROOTED),
        ("src/parser/mod.rs", entry.as_str()),
        ("src/parser/lexer.rs", lexer.as_str()),
    ];
    let (_temp, root) = rust_project(&sources);
    for levels in ["", DENIED_IMPORT] {
        write(&root, "Cargo.toml", &format!("{MANIFEST}{levels}"));
        assert_eq!(lint(&root), (Some(0), Vec::new()), "{levels}");
    }
}

// DECISION: D302
#[test]
fn a_type_may_be_opened_from_a_file_whose_name_is_a_keyword() {
    let entry = ENTRY.replace("lexer", "r#type");
    let sources = [
        ("src/lib.rs", ROOTED),
        ("src/parser/mod.rs", entry.as_str()),
        ("src/parser/type.rs", LEXER),
    ];
    let (_temp, root) = rust_project(&sources);
    assert_eq!(lint(&root), (Some(0), Vec::new()));
}

#[test]
fn allowing_all_warnings_silences_no_lint_of_the_profile() {
    let allowed = format!("{EXCEPTION}#[allow(warnings)]\n{NARROWING}");
    let (_temp, root) = rust_project(&[("src/lib.rs", &allowed)]);
    let expected = [
        "clippy::allow_attributes src/lib.rs:2",
        "clippy::as_conversions src/lib.rs:4",
    ];
    assert_eq!(located(&lint(&root).1), expected);
    write(&root, "src/lib.rs", FLAWED);
    let reported = located(&lint(&root).1);
    assert_eq!(reported.len(), 3, "{reported:?}");
    write(&root, "Cargo.toml", &format!("{MANIFEST}{SILENT}"));
    assert_eq!(located(&lint(&root).1), reported);
}
