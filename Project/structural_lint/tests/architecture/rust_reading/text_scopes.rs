use super::project::{compiled, library};
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::rust_resolution::used_outside;
use serde_json::json;

const ID: &str = "std::process::id";
const OWN: &str = "pub mod process { pub fn id() -> u8 { 1 } }\n";
const GIVEN: [(&str, u8); 15] = [
    (
        "fore::same! { use std::process; pub fn run() {\nprocess::id(); } }",
        2,
    ),
    (
        "fore::same! { use std::process as own; pub fn run() {\nown::id(); } }",
        2,
    ),
    (
        "fore::same! { use std::{fs, process::{self}}; pub fn run() {\nprocess::id(); let _ = fs::read(\"a\"); } }",
        2,
    ),
    (
        "fore::same! { use std::process::*; pub fn run() {\nid(); } }",
        2,
    ),
    (
        "fore::same! {\nuse std::process::id; pub fn run() {\nid(); } }",
        2,
    ),
    (
        "fore::same! { use std::process;\nuse process::id as number; pub fn run() {\nnumber(); } }",
        2,
    ),
    (
        "fore::same! { pub mod near { use std::process; pub fn run() {\nprocess::id(); } } }",
        2,
    ),
    (
        "fore::same! { pub mod near { use std::process::*; pub fn run() {\nid(); } } }",
        2,
    ),
    (
        "fore::same! { pub mod near { use std::process; pub fn run() {\nself::process::id(); } } }",
        2,
    ),
    (
        "use std::process; fore::same! { pub mod near { use super::*; pub fn run() {\nprocess::id(); } } }",
        2,
    ),
    (
        "fore::same! { use std::process; }\npub fn run() { process::id(); }",
        2,
    ),
    (
        "fore::same! { use std::process::*; }\npub fn run() { id(); }",
        2,
    ),
    (
        "macro_rules! made { () => { fore::same! { use std::process; pub fn run() {\nprocess::id(); } } } }\nmade!();",
        2,
    ),
    (
        "macro_rules! made { () => { { use std::process;\nprocess::id() } } }\npub fn run() { made!(); }\npub fn far() { fore::json!(1); }",
        2,
    ),
    (
        "#[macro_export] macro_rules! made { () => { { use std::process;\nprocess::id() } } }\npub fn far() { fore::json!(1); }",
        2,
    ),
];
const RIVALS: [(&str, &[&str]); 4] = [
    (
        "fore::cfg_if! { if #[cfg(unix)] { use std::process as own; } else { use crate::process as own; } }",
        &["3 std::process::id"],
    ),
    (
        "fore::cfg_if! { if #[cfg(windows)] { use crate::process as own; } else { use std::process as own; } }",
        &["3 std::process::id"],
    ),
    (
        "fore::cfg_if! { if #[cfg(unix)] { use crate::process as own; } else { use self::process as own; } }",
        &[],
    ),
    (
        "fore::same! { pub mod own { pub mod process { pub fn id() {} } pub fn run() { process::id(); } pub fn id() {} } }",
        &[],
    ),
];

// DECISION: D105
#[test]
fn an_import_in_the_text_of_a_foreign_macro_gives_its_name() {
    for (source, line) in GIVEN {
        let found = banned(&library(source), &[ID]);
        assert_eq!(found, [format!("{line} {ID}")], "{source}");
    }
}

#[test]
fn every_import_that_the_text_may_leave_is_heard() {
    for (text, expected) in RIVALS {
        let source = format!("{OWN}{text}\npub fn far() {{ own::id(); }}\n");
        assert_eq!(banned(&library(&source), &[ID]), expected, "{source}");
    }
}

#[test]
fn an_import_in_macro_text_is_found_through_a_facade() {
    for import in ["use crate::one::process;", "use crate::one::*;"] {
        let part = format!("{import}\npub fn run() {{ process::id(); }}\n");
        let consumer = compiled(&[
            ("src/lib.rs", "pub mod one;\npub mod part;\n"),
            ("src/one.rs", "fore::same! { pub use std::process; }\n"),
            ("src/part.rs", &part),
        ]);
        assert_eq!(banned(&consumer, &[ID]), ["2 std::process::id"], "{import}");
    }
}

#[test]
fn a_module_in_macro_text_stands_between_its_names_and_the_file() {
    let far = ("src/far/mod.rs", "pub struct Thing;\npub fn help() {}\n");
    for (text, uses) in [
        ("use super::Thing; pub fn run(_: Thing) {}", json!({})),
        ("pub fn run() { super::help() }", json!({})),
        (
            "pub fn run() { super::super::far::help() }",
            json!({"src/far": ["src/app/mod.rs:2 uses src/far/mod.rs"]}),
        ),
    ] {
        let app = format!(
            "pub struct Thing; pub fn help() {{}}\n\
             fore::cfg_if! {{ if #[cfg(unix)] {{ pub mod near {{ {text} }} }} else {{ }} }}\n"
        );
        let library = "pub mod app;\npub mod far;\npub struct Thing;\npub fn help() {}\n";
        let consumer = compiled(&[("src/lib.rs", library), ("src/app/mod.rs", &app), far]);
        consumer.passes();
        assert_eq!(used_outside(&consumer, "src/app"), uses, "{text}");
    }
}

#[test]
fn a_wildcard_may_bring_what_the_text_of_a_foreign_macro_declares() {
    let made = "fore::same! { pub mod made { pub struct Near; impl Near { pub fn new() {} } } }\n";
    let library = library(&format!(
        "{made}pub mod part {{ use crate::made::*; pub fn run() {{ Near::new(); }} }}\n"
    ));
    library.passes();
}

const OF_THE_TEXT: [(&str, &[&str]); 2] = [
    (
        "use std::process as near;\nfore::none! { mod near { pub fn id() {} } fn go() { near::id() } }\n\
         pub fn run() {\nnear::id(); }\n",
        &["4 std::process::id"],
    ),
    (
        "fore::none! { mod near { mod inner { fn go() { super::own() } } } }\n",
        &[],
    ),
];

#[test]
fn a_name_in_macro_text_belongs_to_the_module_around_it() {
    for (source, expected) in OF_THE_TEXT {
        assert_eq!(banned(&library(source), &[ID]), expected, "{source}");
    }
}

#[test]
fn a_module_in_macro_text_does_not_see_the_imports_around_it() {
    let thing = "pub struct Thing;\nimpl Thing { pub fn new() {} }\n";
    let app = "fore::none! { use crate::far::Thing; mod inner { use crate::low::*; fn go() {\n\
               Thing::new() } } }\n";
    let consumer = compiled(&[
        ("src/lib.rs", "pub mod app;\npub mod far;\npub mod low;\n"),
        ("src/app/mod.rs", app),
        ("src/far/mod.rs", thing),
        ("src/low/mod.rs", thing),
    ]);
    let expected = json!({
        "src/far": ["src/app/mod.rs:1 uses src/far/mod.rs"],
        "src/low": ["src/app/mod.rs:1 uses src/low/mod.rs", "src/app/mod.rs:2 uses src/low/mod.rs"],
    });
    assert_eq!(used_outside(&consumer, "src/app"), expected);
}
