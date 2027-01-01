use super::project::{compiled, library, used};
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::rust_resolution::used_outside;
use serde_json::json;

const ID: &str = "std::process::id";
const OWN: &str = "pub mod process { pub fn id() -> u8 { 1 } }\n";
const GIVEN: [(&str, u8); 16] = [
    (
        "fore::same! { use std::{{process}, fs}; pub fn run() {\nprocess::id(); let _ = fs::read(\"a\"); } }",
        2,
    ),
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

const BESIDE_ANOTHER: [(&str, &[&str]); 6] = [
    (
        "use std::process; pub mod near { mod process {} pub fn go() {} }\n\
         pub fn run() { fore::same! { use near::*; } go(); process::id(); }",
        &["2 std::process::id"],
    ),
    (
        "use std::process; pub mod near { pub fn process() {} }\n\
         pub fn run() { fore::same! { use crate::near::process; } process(); process::id(); }",
        &["2 std::process::id"],
    ),
    (
        "use std::process; pub mod near { pub mod process { pub fn id() {} } }\n\
         pub mod inner { use super::*; fore::same! { use crate::near::process; }\n\
         pub fn run() { process::id(); } }",
        &[],
    ),
    (
        "pub mod near { pub mod process { pub fn id() {} } }\n\
         pub fn run() { use self::near::*; fore::same! { use std::process; } process::id(); }",
        &["2 std::process::id"],
    ),
    (
        "fore::same! { use std::*; }\nfore::same! { pub mod process { pub fn id() {} } }\n\
         pub fn run() { process::id(); }",
        &[],
    ),
    (
        "pub fn run() { fore::same! { use std::*; }\n\
         fore::same! { pub mod process { pub fn id() {} } } process::id(); }",
        &[],
    ),
];

#[test]
fn an_import_in_macro_text_closes_what_the_same_line_of_code_closes() {
    for (source, expected) in BESIDE_ANOTHER {
        assert_eq!(banned(&library(source), &[ID]), expected, "{source}");
    }
}

#[test]
fn a_wildcard_in_macro_text_counts_on_the_module_it_opens() {
    for import in ["use far::*;", "use far::{*};", "use self::far::*;"] {
        let app =
            format!("use crate::far;\nfore::same! {{ {import} }}\npub fn run() {{ help() }}\n");
        let consumer = compiled(&[
            ("src/lib.rs", "pub mod app;\npub mod far;\n"),
            ("src/app/mod.rs", &app),
            ("src/far/mod.rs", "pub fn help() {}\n"),
        ]);
        consumer.passes();
        let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses src/far/mod.rs"));
        assert_eq!(
            used_outside(&consumer, "src/app"),
            json!({ "src/far": used }),
            "{import}"
        );
    }
}

const LISTS: [&str; 9] = [
    "use crate::far::{deep::go};",
    "use crate::far::{deep::*};",
    "use crate::far::{{deep::go}};",
    "use crate::{{far::help}, far::deep::go};",
    "use crate::far::{self, deep::go};",
    "use crate::far::{{self}, deep::go};",
    "use crate::far::{*, deep::go};",
    "use crate::far::{{*}, deep::go};",
    "use crate::far::{deep::{self as low, go}};",
];

#[test]
fn a_list_in_macro_text_counts_on_the_same_files_as_in_code() {
    for import in LISTS {
        let read = |line: &str| {
            let top = format!("{line}\npub fn run() {{}}\n");
            let files = [
                ("src/lib.rs", "pub mod far;\npub mod top;\n"),
                ("src/far/mod.rs", "pub mod deep;\npub fn help() {}\n"),
                ("src/far/deep/mod.rs", "pub fn go() {}\n"),
                ("src/top/mod.rs", &top),
            ];
            used(&files, "src/top")
        };
        let in_code = read(import);
        assert_ne!(in_code, json!({}), "{import}");
        assert_eq!(
            read(&format!("fore::same! {{ {import} }}")),
            in_code,
            "{import}"
        );
    }
}

#[test]
fn a_list_of_names_that_a_macro_fills_in_counts_on_the_module_before_it() {
    let expected = json!({"src/far": ["src/top/mod.rs:1 uses src/far/mod.rs"]});
    for top in [
        "macro_rules! made { ($name:ident) => { use crate::far::{$name}; } }\n",
        "fore::none! { use crate::far::{#name}; }\n",
    ] {
        let files = [
            ("src/lib.rs", "pub mod far;\npub mod top;\n"),
            ("src/far/mod.rs", "pub fn help() {}\n"),
            ("src/top/mod.rs", top),
        ];
        assert_eq!(used(&files, "src/top"), expected, "{top}");
    }
}

#[test]
fn a_wildcard_or_a_new_name_right_behind_the_crate_or_a_parent_counts_as_in_code() {
    for import in [
        "use crate::*;",
        "use crate::{*};",
        "use super::super::*;",
        "use super::{super::*};",
        "use super::*;",
        "use crate as me;",
        "use crate::{self as me};",
        "use super as me;",
        "use super::{self as me};",
        "use super::super as me;",
    ] {
        let read = |line: &str| {
            let user = format!("{line}\npub fn run() {{}}\n");
            let files = [
                ("src/lib.rs", "pub mod far;\npub fn help() {}\n"),
                ("src/far/mod.rs", "pub mod user;\npub fn near() {}\n"),
                ("src/far/user/mod.rs", &user),
            ];
            used(&files, "src/far/user")
        };
        let in_code = read(import);
        assert_ne!(in_code, json!({}), "{import}");
        let own = import.replace("crate", "$crate");
        for text in [
            format!("fore::same! {{ {import} }}"),
            format!("#[macro_export] macro_rules! made {{ () => {{ {own} }} }}"),
        ] {
            assert_eq!(read(&text), in_code, "{text}");
        }
    }
}

struct Opened {
    one: &'static str,
    two: &'static str,
    top: &'static str,
    lines_of_one: &'static [u8],
    lines_of_two: &'static [u8],
}

const OPEN: &str = "pub mod own { pub fn go() {} }\n";
const CLOSED: &str = "mod own { pub fn go() {} } pub fn word() { own::go() }\n";
const PLAIN: &str = "pub fn go() {}\n";
const OPENED: [Opened; 4] = [
    Opened {
        one: OPEN,
        two: PLAIN,
        top: "use crate::two as own;\npub fn run() { fore::same! { use T::*; use crate::one as T; }\nown::go() }\n",
        lines_of_one: &[2, 3],
        lines_of_two: &[1],
    },
    Opened {
        one: CLOSED,
        two: PLAIN,
        top: "use crate::two as own;\npub fn run() { fore::same! { use T::*; } use crate::one as T;\nword(); own::go() }\n",
        lines_of_one: &[2],
        lines_of_two: &[1, 3],
    },
    Opened {
        one: OPEN,
        two: OPEN,
        top: "fore::same! { use crate::two::*; }\npub fn run() { fore::same! { use crate::one::*; }\nown::go() }\n",
        lines_of_one: &[2, 3],
        lines_of_two: &[1],
    },
    Opened {
        one: CLOSED,
        two: OPEN,
        top: "fore::same! { use crate::two::*; }\npub fn run() { fore::same! { use crate::one::*; }\nword(); own::go() }\n",
        lines_of_one: &[2],
        lines_of_two: &[1, 3],
    },
];

#[test]
fn a_wildcard_in_the_text_of_a_block_gives_what_its_module_opens() {
    for opened in OPENED {
        let files = [
            ("src/lib.rs", "pub mod one;\npub mod two;\npub mod top;\n"),
            ("src/one/mod.rs", opened.one),
            ("src/two/mod.rs", opened.two),
            ("src/top/mod.rs", opened.top),
        ];
        let lines = |lines: &[u8], file: &str| {
            let lines = lines.iter();
            Vec::from_iter(lines.map(|line| format!("src/top/mod.rs:{line} uses {file}")))
        };
        let expected = json!({
            "src/one": lines(opened.lines_of_one, "src/one/mod.rs"),
            "src/two": lines(opened.lines_of_two, "src/two/mod.rs"),
        });
        assert_eq!(used(&files, "src/top"), expected, "{top}", top = opened.top);
    }
}
