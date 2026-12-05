// DECISION: D258
use super::entry_bypass::{found, past};
use super::measured::measured;
use crate::structural_lint::tests::architecture::Language;

const RULE: &str = "entry-bypass";

const PARTS: &str = "pub mod group;\npub mod paths;\n";

const TREE: [(&str, &str); 6] = [
    ("src/lib.rs", "pub mod shared;\npub mod user;\n"),
    (
        "src/shared/paths/mod.rs",
        "pub mod glob_patterns;\npub fn path() -> i32 { 2 }\n",
    ),
    (
        "src/shared/paths/glob_patterns.rs",
        "pub fn glob() -> i32 { 3 }\n",
    ),
    ("src/shared/group/mod.rs", "pub mod leaf;\n"),
    (
        "src/shared/group/leaf/mod.rs",
        "pub fn leaf() -> i32 { 4 }\n",
    ),
    (
        "src/user/mod.rs",
        "pub fn user() -> i32 {\n    crate::shared::paths::path()\n        + crate::shared::group::leaf::leaf()\n        + crate::shared::paths::glob_patterns::glob()\n}\n",
    ),
];

const PATHS: &str = "src/shared/paths/mod.rs";
const GLOB: &str = "src/shared/paths/glob_patterns.rs";
const LEAF: &str = "src/shared/group/leaf/mod.rs";
const SHARED: &str = "src/shared/mod.rs";

fn bypasses(table: &str, beside: &[(&str, &str)]) -> Vec<String> {
    let mut files: Vec<_> = TREE.to_vec();
    files.push((SHARED, table));
    files.extend_from_slice(beside);
    found(&measured(Language::Rust, RULE, &files))
}

fn line(number: usize) -> String {
    format!("src/user/mod.rs:{number}")
}

#[test]
fn a_directory_of_submodule_declarations_lets_outside_code_take_each_subdirectory_entry() {
    let attributed = format!("{PARTS}#[cfg(test)]\nmod tests;\n");
    let tests = [("src/shared/tests/mod.rs", "#[test]\nfn passes() {}\n")];
    let cases: [(&str, &[(&str, &str)]); 2] = [(PARTS, &[]), (&attributed, &tests)];
    for (table, beside) in cases {
        let inside_the_closed_one = past(&line(4), GLOB, PATHS);
        assert_eq!(bypasses(table, beside), [inside_the_closed_one], "{table}");
    }
}

#[test]
fn a_directory_with_code_of_its_own_is_used_only_through_its_entry() {
    let owned = format!("{PARTS}pub fn own() {{}}\n");
    let reexported = format!("{PARTS}pub use paths::path;\n");
    let inline = format!("{PARTS}pub mod inline {{}}\n");
    let declared = format!("{PARTS}mod x;\n");
    let beside = [("src/shared/x.rs", "pub fn x() {}\n")];
    let cases: [(&str, &[(&str, &str)]); 4] = [
        (&owned, &[]),
        (&reexported, &[]),
        (&inline, &[]),
        (&declared, &beside),
    ];
    let closed = [
        past(&line(2), PATHS, SHARED),
        past(&line(3), LEAF, SHARED),
        past(&line(4), GLOB, SHARED),
    ];
    for (table, beside) in cases {
        assert_eq!(bypasses(table, beside), closed, "{table}");
    }
}

#[test]
fn a_rust_directory_without_mod_rs_is_closed_to_every_outside_use() {
    let files = [
        (
            "src/lib.rs",
            "#[path = \"shared/paths/mod.rs\"]\npub mod paths;\npub mod user;\n",
        ),
        (PATHS, "pub fn path() -> i32 { 2 }\n"),
        (
            "src/user/mod.rs",
            "pub fn user() -> i32 { crate::paths::path() }\n",
        ),
    ];
    let closed = format!(
        "{source} uses {PATHS} inside src/shared, which has no entry mod.rs, lib.rs, main.rs or __init__.py",
        source = line(1)
    );
    assert_eq!(found(&measured(Language::Rust, RULE, &files)), [closed]);
}

#[test]
fn a_python_package_is_closed_even_when_its_init_is_empty() {
    let files = [
        ("src/shared/__init__.py", ""),
        (
            "src/shared/paths/__init__.py",
            "def path():\n    return 2\n",
        ),
        ("src/user/__init__.py", ""),
        ("src/user/run.py", "from shared.paths import path\n"),
    ];
    let paths = "src/shared/paths/__init__.py";
    let closed = past("src/user/run.py:1", paths, "src/shared/__init__.py");
    assert_eq!(found(&measured(Language::Python, RULE, &files)), [closed]);
}
