// DECISION: D225
use super::measured::measured;
use crate::structural_lint::tests::architecture::{Consumer, Language};

const RULE: &str = "unopened-pub";
const LIB: &str = "pub mod parser;\n";
const PUBLIC: &str = "pub fn next_token() {}\n";
const PARSER: &str = "src/parser/mod.rs";
const LEXER: &str = "src/parser/lexer.rs";
const CLOSED: &str = "mod lexer;\n";
const OPENING: &str = "mod lexer;\npub use lexer::next_token;\n";
const ITEMS: &str = "pub struct S;
pub enum E {}
pub union U { a: u8 }
pub type T = u8;
pub trait R {}
pub const C: u8 = 0;
pub static V: u8 = 0;
";
const SIGNATURE: &str = "pub struct Tree;\npub fn parse() -> Tree { Tree }\n";
const MEMBERS: &str = "pub struct Tree { pub root: u8 }
impl Tree {
    pub fn depth(&self) {}
}
";
const BY_PATH: &str = "pub(in crate::parser) fn next_token() {}
pub struct Tree {
    pub(in crate::parser) root: u8,
}
impl Tree {
    pub(in crate::parser) fn depth(&self) {}
}
";

fn project(files: &[(&str, &str)]) -> Consumer {
    let consumer = measured(Language::Rust, RULE, files);
    consumer.configure(
        "target: directory\n    include: [src, 'src/**']\n",
        "target: file\n    include: ['src/**']\n    exclude: ['**/tests/**']\n    extensions: [.rs]\n",
    );
    consumer
}

fn found(files: &[(&str, &str)]) -> Vec<String> {
    listed(&project(files))
}

fn listed(consumer: &Consumer) -> Vec<String> {
    let findings = consumer.lint().into_iter();
    let mut found: Vec<String> = findings
        .map(|item| {
            assert_eq!(item.rule, RULE, "{}", item.message);
            assert!(item.level.blocking(), "{}", item.message);
            let line = item.line.unwrap_or_default();
            let subject = item.message.split(';').next().unwrap_or_default();
            format!("{path}:{line} {subject}", path = item.path)
        })
        .collect();
    found.sort();
    found
}

fn parser(entry: &str, lexer: &str) -> Vec<String> {
    found(&[("src/lib.rs", LIB), (PARSER, entry), (LEXER, lexer)])
}

fn unopened(line: usize, name: &str) -> String {
    format!("{LEXER}:{line} {name} is pub, but the entry {PARSER} does not open it with pub use")
}

// INVARIANT: I042
#[test]
fn a_pub_item_its_directory_entry_does_not_open_is_a_finding() {
    for entry in [CLOSED, "pub mod lexer;\n"] {
        assert_eq!(parser(entry, PUBLIC), [unopened(1, "next_token")]);
    }
    assert!(parser(OPENING, PUBLIC).is_empty());
    for modifier in ["pub(super) ", "pub(crate) ", ""] {
        let lowered = PUBLIC.replace("pub ", modifier);
        assert!(parser(CLOSED, &lowered).is_empty(), "{modifier}");
    }
    let names = ["S", "E", "U", "T", "R", "C", "V"].into_iter().enumerate();
    let each: Vec<String> = names
        .map(|(index, name)| unopened(index + 1, name))
        .collect();
    assert_eq!(parser(CLOSED, ITEMS), each);
    let every = "mod lexer;\npub use lexer::{S, E, U, T, R, C, V};\n";
    assert!(parser(every, ITEMS).is_empty());
    for modifier in ["pub(super) ", "pub(crate) ", ""] {
        let lowered = ITEMS.replace("pub ", modifier);
        assert!(parser(CLOSED, &lowered).is_empty(), "{modifier}");
    }
    let parse = "mod lexer;\npub use lexer::parse;\n";
    assert_eq!(parser(parse, SIGNATURE), [unopened(1, "Tree")]);
    let tree = "mod lexer;\npub use lexer::Tree;\n";
    for modifier in ["pub ", "pub(super) ", "pub(crate) "] {
        let members = MEMBERS.replace("{ pub ", &format!("{{ {modifier}"));
        let members = members.replace("    pub ", &format!("    {modifier}"));
        assert!(parser(tree, &members).is_empty(), "{members}");
    }
    let rules = "macro_rules! token { () => { pub fn made() {} }; }\n";
    assert!(parser(CLOSED, rules).is_empty());
}

// INVARIANT: I043
#[test]
fn a_visibility_that_names_a_directory_by_its_path_is_a_finding() {
    let named =
        |line| format!("{LEXER}:{line} pub(in crate::parser) names a directory by its path");
    let entry = "mod lexer;\npub use lexer::Tree;\n";
    assert_eq!(parser(entry, BY_PATH), [1, 3, 6].map(named));
    let import = "pub(in crate::parser) use std::fmt::Debug;\n";
    assert_eq!(parser(CLOSED, import), [named(1)]);
}

// INVARIANT: I044
#[test]
fn only_the_entry_of_the_file_directory_decides() {
    let nested = |entry, above| {
        found(&[
            ("src/lib.rs", "mod a;\n"),
            ("src/a/mod.rs", above),
            ("src/a/parser/mod.rs", entry),
            ("src/a/parser/lexer.rs", PUBLIC),
        ])
    };
    assert!(nested(OPENING, "mod parser;\n").is_empty());
    let above = "pub mod parser;\npub use parser::lexer::next_token;\n";
    let refused = unopened(1, "next_token").replace("src/", "src/a/");
    assert_eq!(nested("pub mod lexer;\n", above), [refused]);
    let beside_root = [("src/lib.rs", "mod lexer;\n"), ("src/lexer.rs", PUBLIC)];
    let refused = unopened(1, "next_token")
        .replace(PARSER, "src/lib.rs")
        .replace(LEXER, "src/lexer.rs");
    assert_eq!(found(&beside_root), [refused]);
    let without_entry = [
        ("src/lib.rs", "mod loose { pub mod demo; }\n"),
        ("src/loose/demo.rs", PUBLIC),
        ("src/examples/sample.rs", PUBLIC),
    ];
    let consumer = project(&without_entry);
    let roots = "rust_roots: [src/lib.rs, src/examples/sample.rs]\n";
    consumer.configure("rust_roots: [src/lib.rs]\n", roots);
    assert!(listed(&consumer).is_empty());
}

#[test]
fn every_form_of_pub_use_opens_an_item_and_a_narrower_use_does_not() {
    for opening in [
        "pub use lexer::{next_token};\n",
        "pub use lexer::next_token as advance;\n",
        "pub use lexer::*;\n",
        "pub use self::lexer::next_token;\n",
        "pub use crate::parser::lexer::next_token;\n",
    ] {
        let entry = [CLOSED, opening].concat();
        assert!(parser(&entry, PUBLIC).is_empty(), "{opening}");
    }
    let library = format!("extern crate self as own;\n{LIB}");
    for opening in [
        "pub use own::parser::lexer::next_token;\n",
        "pub use crate::own::parser::lexer::next_token;\n",
        "use own::parser::lexer as inner;\npub use inner::next_token;\n",
    ] {
        let entry = [CLOSED, opening].concat();
        let files = [
            ("src/lib.rs", library.as_str()),
            (PARSER, &entry),
            (LEXER, PUBLIC),
        ];
        assert!(found(&files).is_empty(), "{opening}");
    }
    for narrow in ["pub(super) use", "pub(crate) use", "use"] {
        let entry = format!("mod lexer;\n{narrow} lexer::next_token;\n");
        assert_eq!(parser(&entry, PUBLIC), [unopened(1, "next_token")]);
    }
}

#[test]
fn a_trait_opened_without_a_name_is_open() {
    let walk = "pub trait Walk {}\n";
    for opening in [
        "pub use lexer::Walk as _;\n",
        "pub mod prelude { pub use super::lexer::Walk as _; }\n",
    ] {
        assert!(parser(&[CLOSED, opening].concat(), walk).is_empty());
    }
    let kept = [CLOSED, "use lexer::Walk as _;\n"].concat();
    assert_eq!(parser(&kept, walk), [unopened(1, "Walk")]);
}

#[test]
fn an_item_opened_in_the_text_of_a_foreign_macro_is_open() {
    let found = |line: &str| {
        let entry = format!("{CLOSED}fore::same! {{ {line} }}\n");
        let consumer = project(&[("src/lib.rs", LIB), (PARSER, &entry), (LEXER, PUBLIC)]);
        consumer.external("rust: [std, fore]");
        listed(&consumer)
    };
    assert!(found("pub use lexer::next_token;").is_empty());
    assert!(found("pub use lexer::*;").is_empty());
    assert_eq!(found("use lexer::next_token;"), [unopened(1, "next_token")]);
}

#[test]
fn an_opened_item_may_share_its_name_with_an_import_or_a_module() {
    for namesake in ["use std::env as next_token;\n", "mod next_token {}\n"] {
        let lexer = [namesake, PUBLIC].concat();
        for path in ["lexer", "facade"] {
            let entry = format!("mod facade;\nmod lexer;\npub use {path}::next_token;\n");
            let files = [
                ("src/lib.rs", LIB),
                (PARSER, &entry),
                (
                    "src/parser/facade.rs",
                    "pub use super::lexer::next_token;\n",
                ),
                (LEXER, &lexer),
            ];
            assert!(found(&files).is_empty(), "{path} {namesake}");
        }
    }
    let entry = "mod inner;\nmod lexer;\npub use inner::lexer::*;\n";
    let files = [
        ("src/lib.rs", LIB),
        (PARSER, entry),
        (
            "src/parser/inner.rs",
            "pub(super) use super::lexer;\nfn lexer() {}\n",
        ),
        (LEXER, PUBLIC),
    ];
    assert!(found(&files).is_empty());
}

#[test]
fn an_item_reexported_by_a_file_the_entry_opens_is_open() {
    for opening in ["pub use facade::next_token;\n", "pub use facade::*;\n"] {
        let entry = ["mod facade;\nmod lexer;\n", opening].concat();
        let files = [
            ("src/lib.rs", LIB),
            (PARSER, &entry),
            (
                "src/parser/facade.rs",
                "pub use super::lexer::next_token;\n",
            ),
            (LEXER, PUBLIC),
        ];
        assert!(found(&files).is_empty(), "{opening}");
    }
}

const INSIDE_THE_ENTRY: [&str; 7] = [
    "pub mod prelude { pub use super::lexer::next_token; }",
    "pub mod prelude { pub use crate::parser::lexer::*; }",
    "pub mod prelude { pub mod words { pub use crate::parser::lexer::next_token; } }",
    "#[cfg(unix)] pub mod prelude { pub use super::lexer::next_token; }",
    "mod inner { pub mod words { pub use crate::parser::lexer::next_token; } } pub use inner::words;",
    "mod inner { pub mod words { pub use crate::parser::lexer::next_token; } } pub use inner::*;",
    "mod inner { pub use super::lexer::next_token; } pub use inner::next_token;",
];
const CLOSED_IN_THE_ENTRY: [&str; 4] = [
    "mod prelude { pub use super::lexer::next_token; }",
    "pub(crate) mod prelude { pub use super::lexer::next_token; }",
    "mod prelude { pub mod words { pub use crate::parser::lexer::next_token; } }",
    "pub mod prelude { pub(crate) use super::lexer::next_token; }",
];

#[test]
fn an_item_an_open_module_inside_the_entry_opens_is_open() {
    for opening in INSIDE_THE_ENTRY {
        let entry = [CLOSED, opening].concat();
        assert!(parser(&entry, PUBLIC).is_empty(), "{opening}");
    }
    for narrow in CLOSED_IN_THE_ENTRY {
        let entry = [CLOSED, narrow].concat();
        let refused = [unopened(1, "next_token")];
        assert_eq!(parser(&entry, PUBLIC), refused, "{narrow}");
    }
    for opening in [
        "pub mod words;",
        "mod words;\npub use self::words as opened;",
    ] {
        let in_its_own_file = [
            ("src/lib.rs", LIB),
            (PARSER, &format!("mod lexer;\n{opening}\n")),
            ("src/parser/words.rs", "pub use super::lexer::next_token;\n"),
            (LEXER, PUBLIC),
        ];
        let refused = [unopened(1, "next_token")];
        assert_eq!(found(&in_its_own_file), refused, "{opening}");
    }
}

const BESIDE_A_CRATE: [&str; 10] = [
    "mod std { pub use super::lexer::*; }\npub use ::std as other;\n",
    "pub use ::std::io;\n",
    "pub use ::std::io as other;\n",
    "pub use ::std::io::*;\n",
    "pub use std::io;\npub use self::io::Read;\n",
    "thread_local! { static LEVEL: u8 = const { 1 }; }\npub use std::io;\npub use self::io::Read;\n",
    "#[cfg(unix)] pub use std::io;\n#[cfg(unix)] pub use self::io::Read;\n",
    "thread_local! { static LEVEL: u8 = const { 1 }; }\n#[cfg(unix)] pub use std::io;\n#[cfg(unix)] pub use self::io::Read;\n",
    "thread_local! { static LEVEL: u8 = const { 1 }; }\npub use std::io::Read;\n",
    "thread_local! { static LEVEL: u8 = const { 1 }; }\nuse lexer as words;\npub use words::next_token as other;\n",
];

#[test]
fn a_crate_that_the_entry_opens_opens_no_item_of_its_files() {
    let lexer = [PUBLIC, "pub fn unseen() {}\n"].concat();
    let opened = |beside: &str| parser(&[OPENING, beside].concat(), &lexer);
    for beside in BESIDE_A_CRATE {
        assert_eq!(opened(beside), [unopened(2, "unseen")], "{beside}");
    }
}

#[test]
fn a_constant_without_a_name_has_nothing_to_open() {
    let lexer = ["pub const _: () = ();\n", PUBLIC].concat();
    assert_eq!(parser(CLOSED, &lexer), [unopened(2, "next_token")]);
}

#[test]
fn a_visible_module_does_not_hide_an_opened_item_of_the_same_name() {
    let files = [
        ("src/lib.rs", LIB),
        (
            PARSER,
            "mod facade;\nmod lexer;\npub use facade::next_token;\n",
        ),
        (
            "src/parser/facade.rs",
            "pub mod next_token {}\npub use super::lexer::next_token;\n",
        ),
        (LEXER, PUBLIC),
    ];
    assert!(found(&files).is_empty());
}

#[test]
fn a_namesake_behind_another_glob_does_not_hide_an_opened_item() {
    let globs = ["pub use super::words::*;\n", "pub use super::lexer::*;\n"];
    for words in [
        "fn next_token() {}\n",
        "use std::mem::drop as next_token;\n",
        "pub struct next_token {}\n",
    ] {
        for facade in [globs.concat(), [globs[1], globs[0]].concat()] {
            let files = [
                ("src/lib.rs", LIB),
                (
                    PARSER,
                    "mod facade;\nmod lexer;\nmod words;\npub use facade::next_token;\n",
                ),
                ("src/parser/facade.rs", &facade),
                ("src/parser/words.rs", words),
                (LEXER, PUBLIC),
            ];
            assert!(found(&files).is_empty(), "{words}{facade}");
        }
    }
}

#[test]
fn a_namesake_of_the_module_in_a_path_does_not_hide_an_opened_item() {
    let words = "use super::words::*;\n";
    let group = "use super::group::*;\n";
    let named = "use super::words::lexer;\n";
    let external = "use std::mem::drop as lexer;\n";
    let orders = [
        [words, group],
        [group, words],
        [named, group],
        [external, group],
    ];
    let function = "pub(super) fn lexer() {}\n";
    let module = "use super::other as lexer;\npub(super) fn word() {}\n";
    for (imports, namesake) in orders
        .iter()
        .map(|order| (order, function))
        .chain(orders[..2].iter().map(|order| (order, module)))
    {
        for opening in ["pub use lexer::next_token;\n", "pub use lexer::*;\n"] {
            let facade = [imports.concat().as_str(), opening].concat();
            let entry = "mod facade;\nmod group;\nmod lexer;\nmod other;\nmod words;\n";
            let files = [
                ("src/lib.rs", LIB),
                (PARSER, &[entry, "pub use facade::next_token;\n"].concat()),
                ("src/parser/facade.rs", &facade),
                ("src/parser/group.rs", "pub(super) use super::lexer;\n"),
                ("src/parser/other.rs", "pub(super) fn next_token() {}\n"),
                ("src/parser/words.rs", namesake),
                (LEXER, PUBLIC),
            ];
            let findings = project(&files).lint();
            assert!(
                findings.iter().all(|item| item.rule != RULE),
                "{facade}{namesake}"
            );
        }
    }
}

#[test]
fn a_module_elsewhere_in_the_crate_does_not_silence_the_rule() {
    let files = [
        ("src/lib.rs", "mod fmt {}\npub mod parser;\n"),
        (PARSER, "mod lexer;\nuse std::fmt;\npub use fmt::Debug;\n"),
        (LEXER, PUBLIC),
    ];
    assert_eq!(found(&files), [unopened(1, "next_token")]);
}

#[test]
fn an_import_that_leads_back_to_itself_is_followed_once() {
    let entry = "mod lexer;\npub use log::log;\n";
    let consumer = project(&[("src/lib.rs", LIB), (PARSER, entry), (LEXER, PUBLIC)]);
    consumer.external("rust: [std, log]");
    assert_eq!(listed(&consumer), [unopened(1, "next_token")]);
    let generated = "std::thread_local! { static C: u8 = 0; }\n";
    for beside in ["", generated] {
        let entry = format!("mod lexer;\npub use std::*;\n{beside}pub use pin::pin;\n");
        let refused = [unopened(1, "next_token")];
        assert_eq!(parser(&entry, PUBLIC), refused, "{beside}");
    }
}

#[test]
fn an_item_opened_by_an_included_file_is_open() {
    for opening in ["pub use facade::next_token;\n", "pub use facade::*;\n"] {
        let entry = ["mod facade;\nmod lexer;\n", opening].concat();
        let files = [
            ("src/lib.rs", LIB),
            (PARSER, &entry),
            ("src/parser/facade.rs", "include!(\"names.rs\");\n"),
            ("src/parser/names.rs", "pub use super::lexer::next_token;\n"),
            (LEXER, PUBLIC),
        ];
        assert!(found(&files).is_empty(), "{opening}");
    }
}

#[test]
fn a_path_through_an_enum_or_another_crate_opens_nothing_else() {
    for opening in ["pub use lexer::Kind::A;\n", "pub use std::lexer::Debug;\n"] {
        let entry = ["mod lexer;\npub use lexer::Kind;\n", opening].concat();
        for beside in [
            "\n",
            "thread_local! { static C: u8 = 0; }\n",
            "use Kind::*;\n",
        ] {
            let lexer = ["pub enum Kind { A }\n", beside, PUBLIC].concat();
            assert_eq!(
                parser(&entry, &lexer),
                [unopened(3, "next_token")],
                "{beside}"
            );
        }
    }
}

#[test]
fn test_code_and_items_of_a_nested_module_keep_their_pub() {
    let lexer = "#[cfg(test)]\npub fn sample() {}\nmod sealed {\n    pub trait Sealed {}\n}\n";
    let files = [
        ("src/lib.rs", LIB),
        (PARSER, "mod lexer;\n#[cfg(test)]\nmod tests;\n"),
        (LEXER, lexer),
        ("src/parser/tests/mod.rs", "mod fixture;\n"),
        ("src/parser/tests/fixture.rs", PUBLIC),
    ];
    assert!(found(&files).is_empty());
}

#[test]
fn a_test_mark_under_a_condition_leaves_a_pub_item_code_of_the_program() {
    for mark in ["test", "cfg(test)"] {
        let lexer = format!("#[cfg_attr(unix, {mark})]\n{PUBLIC}");
        assert_eq!(
            parser(CLOSED, &lexer),
            [unopened(2, "next_token")],
            "{mark}"
        );
    }
}

#[test]
fn unopened_pub_needs_an_enabled_directory_architecture_rule() {
    let consumer = project(&[("src/lib.rs", "pub fn run() {}\n")]);
    consumer.configure(
        "kind: directory-architecture\n",
        "kind: directory-architecture\n    enabled: false\n",
    );
    consumer.invalid();
}

#[test]
fn an_item_that_hides_the_name_of_a_wildcard_is_open_through_the_entry() {
    let files = [
        ("src/lib.rs", "pub mod area;\npub mod types;\n"),
        ("src/types/mod.rs", "pub struct Error; pub struct Other;\n"),
        ("src/area/mod.rs", "pub use shop::*; mod shop;\n"),
        (
            "src/area/shop.rs",
            "pub(crate) use crate::types::*; pub struct Error;\n",
        ),
    ];
    let consumer = project(&files);
    consumer.compiles("src/lib.rs", &[]);
    assert_eq!(listed(&consumer), [""; 0]);
}

#[test]
fn a_closed_item_that_hides_a_name_behind_two_facades_closes_it_in_every_order() {
    let hiding = "fn next_token() {}\npub use super::lexer::*;\n";
    for modules in [
        "mod a; mod lexer; mod c;",
        "mod c; mod lexer; mod a;",
        "mod lexer; mod a; mod c;",
    ] {
        let entry = format!("{modules}\npub use self::a::*;\n");
        let files = [
            ("src/lib.rs", LIB),
            (PARSER, entry.as_str()),
            ("src/parser/a.rs", "pub use super::c::*;\n"),
            ("src/parser/c.rs", hiding),
            (LEXER, "pub fn next_token() {}\npub fn far() {}\n"),
        ];
        assert_eq!(found(&files), [unopened(1, "next_token")], "{modules}");
    }
}
