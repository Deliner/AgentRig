use super::namesakes::{outgoing, outgoing_of, used_outside};
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::{Consumer, declared, rust};
use serde_json::json;
use std::{collections::BTreeSet, fs};

const ROOTS: &str = "rust_roots: [src/lib.rs, src/b/mod.rs]";
const PEER: &str = "peer: src/b/mod.rs";

const HIDDEN: [(fn(&Consumer), &str); 8] = [
    (
        |consumer| {
            consumer.write("src/lib.rs", "extern crate peer as own;\npub mod a;\n");
            consumer.source("pub fn run() { own::Missing::call(); }");
        },
        "unresolved Rust name Missing",
    ),
    (
        |consumer| fs::remove_file(consumer.root.join("src/b/mod.rs")).unwrap(),
        "crate root is missing",
    ),
    (
        |consumer| consumer.configure(ROOTS, "rust_roots: [src/lib.rs]"),
        "must appear in rust_roots",
    ),
    (
        |consumer| consumer.configure(PEER, "peer: ../outside.rs"),
        "project-relative",
    ),
    (
        |consumer| {
            consumer.configure(PEER, "peer: src/b/mod.rs\n        serde: src/lib.rs");
            consumer.source("pub use peer::Value;");
            consumer.target("pub use serde::a::Value;");
        },
        "cyclic local Rust crate reference",
    ),
    (
        |consumer| consumer.target("pub use peer::Value;"),
        "unresolved Rust name Value",
    ),
    (
        |consumer| {
            consumer.configure(PEER, "peer: src/b/mod.rs\n        serde: src/b/mod.rs");
            consumer.source("#[derive(serde::Deserialize)] pub struct Value;");
        },
        "local crate macro expansion",
    ),
    (
        |consumer| consumer.source("use peer::Missing;"),
        "unresolved Rust name Missing",
    ),
];

pub(super) fn peer(source: &str) -> Consumer {
    let consumer = rust(source);
    let crates = format!("{ROOTS}\n      rust_crates:\n        {PEER}");
    consumer.configure("rust_roots: [src/lib.rs]", &crates);
    consumer
}

#[test]
fn local_crate_edges_match_compiled_consumers() {
    for source in [
        "pub fn run() -> i32 { peer::value() }",
        "use peer as service; pub fn run() -> i32 { service::value() }",
        "pub fn run() -> i32 { ::peer::value() }",
    ] {
        let consumer = peer(source);
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        consumer.passes();
        consumer.write("src/a/part.rs", "pub fn seven() -> i32 { 7 }\n");
        consumer.target(
            "#[path = \"../a/part.rs\"] mod part;\npub fn value() -> i32 { part::seven() }\n",
        );
        consumer.contract("src/a");
        consumer.fails("directory dependency cycle");
    }
}

// DECISION: D136
#[test]
fn a_standard_name_in_a_macro_is_not_sought_in_a_local_crate_opened_by_a_glob() {
    let consumer = peer(
        "use peer::*; macro_rules! body { () => { \
         #[allow(clippy::all, rustdoc::all)] #[rustfmt::skip] fn made() {} }; } \
         pub fn run() -> i32 { body!(); value() }",
    );
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
}

#[test]
fn local_crates_cannot_hide_incomplete_analysis() {
    for (hide, expected) in HIDDEN {
        let consumer = peer("use peer::Value; pub fn run() { Value::call(); }");
        consumer.target("pub struct Value;");
        consumer.external("rust: [std, peer, serde]");
        hide(&consumer);
        consumer.rejects(expected);
    }
}

#[test]
fn a_crate_that_names_itself_sees_its_closed_modules() {
    let consumer = rust("pub fn run() -> i32 { own::b::value() }");
    let own = "rust_roots: [src/lib.rs]\n      rust_crates:\n        own: src/lib.rs";
    consumer.configure("rust_roots: [src/lib.rs]", own);
    consumer.write(
        "src/lib.rs",
        "extern crate self as own; pub mod a; mod b;\n",
    );
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
    consumer.cycles();
}

#[test]
fn a_call_into_a_local_crate_takes_the_function_beside_a_module_of_its_name() {
    let consumer = peer("pub fn run() -> i32 { peer::parse() }");
    consumer.target("pub mod parse;\npub use parse::parse;\n");
    consumer.write("src/b/parse.rs", "pub fn parse() -> i32 { 7 }\n");
    consumer.contract("src/b");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
    let used = json!({"src/b": ["src/a/mod.rs:1 uses src/b/mod.rs"]});
    assert_eq!(used_outside(&consumer, "src/a"), used);
}

#[test]
fn a_call_into_a_local_crate_takes_the_open_module_beside_a_closed_one_of_its_name() {
    let consumer = peer("pub fn run() -> i32 { peer::tools::run() }");
    consumer.target("mod words;\nmod lexer;\npub use words::*;\npub use lexer::*;\n");
    let closed =
        "mod tools { pub fn run() -> i32 { 1 } }\npub fn other() -> i32 { tools::run() }\n";
    consumer.write("src/b/words.rs", closed);
    let open = "pub mod tools { pub fn run() -> i32 { 7 } }\n";
    consumer.write("src/b/lexer.rs", open);
    consumer.contract("src/b");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
    let used = json!({"src/b": ["src/a/mod.rs:1 uses src/b/lexer.rs"]});
    assert_eq!(used_outside(&consumer, "src/a"), used);
}

#[test]
fn a_file_of_a_local_crate_is_known_by_every_name_that_leads_to_it() {
    let entry = "pub mod parse;\npub use parse::parse;\npub fn load() -> u8 { 2 }\n";
    let parse = "pub const fn load() -> u8 { 1 }\npub fn parse() -> u8 { 1 }\n";
    for (source, lines) in [
        (
            "use peer::parse as peer;\npub const ONE: [u8; peer::load() as usize] = [1];\n",
            [1, 2],
        ),
        (
            "use peer::parse;\npub mod page {\npub fn run() -> u8 { super::parse::load() }\n}\n",
            [1, 3],
        ),
        (
            "pub fn run() -> u8 { extern crate peer;\npeer::parse::load() }\n\
             pub fn deep() -> u8 { extern crate peer as own;\nown::parse::load() }\n",
            [2, 4],
        ),
    ] {
        let consumer = peer(source);
        consumer.target(entry);
        consumer.write("src/b/parse.rs", parse);
        consumer.contract("src/b");
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        consumer.passes();
        let used = lines.map(|line| format!("src/a/mod.rs:{line} uses src/b/parse.rs"));
        let found = used_outside(&consumer, "src/a");
        assert_eq!(found, json!({ "src/b": used }), "{source}");
    }
}

#[test]
fn a_local_crate_shows_no_module_that_its_own_closed_import_hides() {
    let consumer = peer("pub use peer::time;\npub fn run() -> bool { self::time() }\n");
    consumer.target(
        "mod lexer;\nmod words;\npub use words::*;\nuse lexer::time;\n\
         pub fn time() -> bool { time::Duration::ZERO.is_zero() }\n",
    );
    consumer.write("src/b/lexer.rs", "pub use std::time;\n");
    let hidden = "pub mod time { pub fn id() -> i32 { 1 } }\n";
    consumer.write("src/b/words.rs", hidden);
    consumer.contract("src/b");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
    let used = ["1", "2"].map(|line| format!("src/a/mod.rs:{line} uses src/b/mod.rs"));
    assert_eq!(used_outside(&consumer, "src/a"), json!({"src/b": used}));
}

#[test]
fn a_crate_is_told_from_a_module_or_a_function_of_its_name() {
    let library =
        "extern crate alloc;\npub mod app; pub mod facade; pub mod words;\npub fn alloc() {}\n";
    let facade = "pub use crate::words::core;\npub fn std() -> u8 { 1 }\n";
    let words = "pub mod core { pub mod level { pub fn own() -> u8 { 1 } } }\n";
    let directories = [("src/facade/mod.rs", facade), ("src/words/mod.rs", words)];
    let of_facade = |line: usize| format!("src/app/mod.rs:{line} uses src/facade/mod.rs");
    let of_words = |line: usize| format!("src/app/mod.rs:{line} uses src/words/mod.rs");
    for (app, used) in [
        (
            "pub fn run() -> usize { crate::alloc::vec::Vec::<u8>::new().len() }\n",
            json!({}),
        ),
        (
            "use crate::facade::*;\nuse std::cmp::max;\npub fn run() -> u8 { max(self::std(), 1) }\n",
            json!({ "src/facade": [of_facade(1), of_facade(3)] }),
        ),
        (
            "use crate::facade::*;\nuse std as noted;\npub fn run() -> u8 { noted() }\n",
            json!({ "src/facade": [of_facade(1), of_facade(2)] }),
        ),
        (
            "use core::level;\nuse crate::facade::core;\npub fn run() -> u8 { level::own() }\n",
            json!({ "src/words": [of_words(1), of_words(2), of_words(3)] }),
        ),
    ] {
        assert_eq!(outgoing_of(library, app, &directories), used, "{app}");
    }
}

#[test]
fn a_crate_is_known_by_the_name_its_root_gives_it() {
    let library = "extern crate self as own;\npub mod app;\npub mod parser;\n";
    let parser = [("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n")];
    for app in [
        "pub fn run() -> u8 { own::parser::run() }\n",
        "pub fn run() -> u8 { ::own::parser::run() }\n",
        "pub fn run() -> u8 { crate::own::parser::run() }\n",
        "pub use own::parser::run;\n",
        "pub fn run() -> u8 { assert!(own::parser::run() > 0); 1 }\n",
    ] {
        let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
        assert_eq!(outgoing_of(library, app, &parser), used, "{app}");
    }
    let used = json!({"src/parser": ["src/app/mod.rs:2 uses src/parser/mod.rs"]});
    let library = "pub mod app;\npub mod parser;\n";
    for app in [
        "extern crate self as own;\npub fn run() -> u8 { own::parser::run() }\n",
        "pub fn run() -> u8 { extern crate self as own;\nown::parser::run() }\n",
    ] {
        assert_eq!(outgoing_of(library, app, &parser), used, "{app}");
    }
}

#[test]
fn a_line_that_names_a_crate_gives_its_module_the_name() {
    let value = "string::String::new().len()";
    let parser = [("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n")];
    for (named, path) in [
        ("extern crate alloc;", "crate::alloc"),
        ("extern crate alloc as heap;", "crate::heap"),
        ("extern crate alloc as heap;", "heap"),
        ("extern crate alloc as heap;", "::heap"),
        ("pub extern crate std as heap;", "crate::heap"),
        (
            "#[cfg(unix)] extern crate alloc as heap; #[cfg(windows)] extern crate std as heap;",
            "crate::heap",
        ),
        (
            "#[cfg(unix)] extern crate alloc as heap; #[cfg(windows)] use std as heap;",
            "crate::heap",
        ),
    ] {
        let library = format!("{named}\npub mod app;\npub mod parser;\n");
        let app = format!("pub fn run() -> usize {{ {path}::{value} }}\n");
        assert_eq!(outgoing_of(&library, &app, &parser), json!({}), "{named}");
    }
}

#[test]
fn a_module_of_a_local_crate_is_no_standard_macro_of_its_name() {
    for (opened, used) in [
        (
            "pub mod format { pub fn value() -> usize { 1 } }",
            "format::value()",
        ),
        (
            "macro_rules! format { () => { 1 } }\n\
             pub mod format { pub fn value() -> usize { format!() } }",
            "format::value()",
        ),
        (
            "#[macro_export] macro_rules! other { () => { 1 } }\n\
             pub mod format { pub fn value() -> usize { 1 } }",
            "format::value()",
        ),
        (
            "pub extern crate alloc;",
            "alloc::string::String::new().len()",
        ),
    ] {
        let name = used.split("::").next().unwrap();
        let consumer = peer(&format!(
            "use peer::{name};\npub fn run() -> usize {{ {used} }}\n\
             pub fn beside() -> String {{ format!(\"\") }}\n\
             pub mod inner {{ use super::*; pub fn text() -> String {{ format!(\"{{}}\", run()) }} }}\n\
             pub mod apart {{ #[macro_export] macro_rules! {name} {{ () => {{ 1 }} }} pub fn run() -> u8 {{ {name}!() }} }}\n"
        ));
        consumer.external("rust: [std, alloc, peer]");
        consumer.target(&format!("{opened}\n"));
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        consumer.passes();
    }
}

#[test]
fn a_macro_of_a_local_crate_stays_unanalyzed_under_a_standard_name() {
    for source in [
        "use peer::format;\npub fn run() { format!(); }\n",
        "use peer::format;\npub mod inner { use super::*; pub fn run() { format!(); } }\n",
    ] {
        let consumer = peer(source);
        consumer.write("src/lib.rs", "#![no_std]\npub mod a;\n");
        consumer.target(
            "#![no_std]\npub mod format {}\n#[macro_export] macro_rules! format { () => { () } }\n",
        );
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        consumer.rejects("local crate macro expansion is not analyzed: peer::format");
    }
}

#[test]
fn a_macro_of_a_local_crate_stays_unanalyzed_when_the_root_opens_it() {
    let consumer = peer("pub fn run() -> u8 { crate::made!() }\n");
    consumer.write("src/lib.rs", "pub use peer::made;\npub mod a;\n");
    consumer.target("#[macro_export] macro_rules! made { () => { 1 } }\n");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.rejects("local crate macro expansion is not analyzed: peer::made");
}

#[test]
fn a_crate_and_a_module_of_one_name_behind_two_wildcards_are_disputed() {
    let parser = "mod words { use super::reader::*; pub use super::lexer::*; }\n\
        mod reader { pub extern crate std as token; }\nmod lexer;\n\
        pub mod facade { pub use super::words::*; pub use super::third::*; }\n\
        mod third { pub extern crate core as token; }\n";
    let lexer = "pub mod token { pub mod mem { pub fn size_of<T>() -> usize { 2 } } }\n";
    let directory = [
        ("src/parser/mod.rs", parser),
        ("src/parser/lexer.rs", lexer),
    ];
    let app = "pub fn run() -> usize { crate::parser::facade::token::mem::size_of::<u8>() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    assert_eq!(outgoing(app, &directory), used);
}

#[test]
fn a_crate_outside_the_configured_ones_stays_unknown_under_another_name() {
    let source = "extern crate core as heap;\npub fn run() -> u8 { heap::mem::take(&mut 1) }\n";
    declared("[std]", source).rejects("unresolved Rust name a::heap");
}

const NAMED_AT_THE_ROOT: [(&str, &[&str]); 4] = [
    ("extern crate core as std;", &["core"]),
    (
        "#[cfg(unix)] extern crate core as std; #[cfg(windows)] extern crate std;",
        &["core", "std"],
    ),
    (
        "#[cfg(windows)] extern crate core as std; #[cfg(unix)] extern crate std;",
        &["core", "std"],
    ),
    (
        "#[cfg(unix)] extern crate std; #[cfg(windows)] extern crate core as std;",
        &["core", "std"],
    ),
];

#[test]
fn a_ban_holds_for_each_crate_that_the_root_gives_the_name() {
    let used = "pub fn run(value: [u8; 2]) { std::mem::forget(value) }\n";
    for (named, given) in NAMED_AT_THE_ROOT {
        let consumer = declared("[std, core]", used);
        let library = format!("#![no_std]\n{named}\npub mod a;\npub mod b;\n{used}");
        consumer.write("src/lib.rs", &library);
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["core::mem::forget", "std::mem::forget"]);
        let held = given.iter().flat_map(|owner| {
            let lines = [1, 5].into_iter();
            lines.map(move |line| format!("{line} {owner}::mem::forget"))
        });
        let (found, held) = (BTreeSet::from_iter(found), BTreeSet::from_iter(held));
        assert_eq!(found, held, "{named}");
    }
}

#[test]
fn a_ban_holds_behind_a_wildcard_of_a_crate_under_another_name() {
    for (named, path) in [
        ("extern crate core as std;", "std"),
        ("extern crate core as own;", "own"),
        (
            "pub mod words { pub extern crate core as own; }",
            "crate::words::own",
        ),
    ] {
        let source =
            format!("use {path}::mem::*;\npub fn run(value: [u8; 2]) {{ forget(value) }}\n");
        let consumer = declared("[std, core]", &source);
        let library = format!("#![no_std]\n{named}\npub mod a;\npub mod b;\n");
        consumer.write("src/lib.rs", &library);
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["core::mem::forget"]);
        assert_eq!(found, ["2 core::mem::forget"], "{library}");
    }
}

#[test]
fn a_crate_name_given_in_one_module_is_known_there_alone() {
    let source = "pub fn near(value: [u8; 2]) { std::mem::forget(value) }\n\
        pub fn far(value: [u8; 2]) { crate::words::std::mem::forget(value) }\n";
    for (path, line) in [("std::mem::forget", 1), ("core::mem::forget", 2)] {
        let consumer = declared("[std, core]", source);
        let library = "pub mod a;\npub mod b;\npub mod words { pub extern crate core as std; }\n";
        consumer.write("src/lib.rs", library);
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(banned(&consumer, &[path]), [format!("{line} {path}")]);
    }
}

#[test]
fn a_ban_holds_for_each_crate_that_a_condition_gives_one_name() {
    let by_path = "\npub fn run(value: [u8; 2]) { imp::mem::forget(value) }\n";
    let by_wildcard = "use imp::mem::*;\npub fn run(value: [u8; 2]) { forget(value) }\n";
    let near = "#[cfg(unix)] extern crate core as imp;";
    let far = "#[cfg(not(unix))] extern crate std as imp;";
    for source in [by_path, by_wildcard] {
        for lines in [[near, far], [far, near]] {
            for banned_path in ["core::mem::forget", "std::mem::forget"] {
                let consumer = declared("[std, core]", source);
                let library = format!("{}\npub mod a;\npub mod b;\n", lines.join("\n"));
                consumer.write("src/lib.rs", &library);
                consumer.compiles("src/lib.rs", &[]);
                let found = banned(&consumer, &[banned_path]);
                assert_eq!(found, [format!("2 {banned_path}")], "{library}");
            }
        }
    }
}

#[test]
fn a_crate_name_is_told_from_one_that_begins_like_it() {
    let source = "\npub fn run(value: [u8; 2]) { own_affinity::mem::forget(value) }\n";
    let consumer = declared("[std, core]", source);
    let library = "extern crate core as own;\n#[cfg(unix)] extern crate std as own_affinity;\n\
        #[cfg(not(unix))] extern crate core as own_affinity;\npub mod a;\npub mod b;\n";
    consumer.write("src/lib.rs", library);
    consumer.compiles("src/lib.rs", &[]);
    let banned = banned(
        &consumer,
        &["core_affinity::mem::forget", "std::mem::forget"],
    );
    assert_eq!(banned, ["2 std::mem::forget"]);
}

const TOOLS: &str = "pub mod tools { pub fn run() -> u8 { 1 } }\n";
const NAMED_BESIDE: [&str; 5] = [
    "pub use crate::parser::tools;\npub fn one() -> u8 { extern crate alloc as tools; 1 }\n",
    "pub use self::part::*;\npub use crate::parser::*;\nmod part;\n",
    "#[cfg(windows)] extern crate alloc as tools;\npub use crate::parser::*;\n",
    "#[cfg(windows)] extern crate alloc as tools;\n\
     #[cfg(not(windows))] pub use crate::parser::tools;\n",
    "#[cfg(windows)] include!(\"part.rs\");\npub use crate::parser::*;\n",
];

#[test]
fn a_crate_name_that_is_closed_or_absent_hides_no_open_module() {
    let library = "pub mod app;\npub mod facade;\npub mod parser;\n";
    let app = "pub fn run() -> u8 { crate::facade::tools::run() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    for facade in NAMED_BESIDE {
        let directories = [
            ("src/parser/mod.rs", TOOLS),
            ("src/facade/mod.rs", facade),
            ("src/facade/part.rs", "extern crate alloc as tools;\n"),
        ];
        assert_eq!(outgoing_of(library, app, &directories), used, "{facade}");
    }
}

#[test]
fn a_module_behind_a_wildcard_is_no_crate_of_its_name() {
    let library = "extern crate alloc as tools;\npub mod app;\npub mod parser;\n";
    let app = "use crate::parser::*;\npub fn run() -> u8 { tools::run() }\n";
    let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses src/parser/mod.rs"));
    let found = outgoing_of(library, app, &[("src/parser/mod.rs", TOOLS)]);
    assert_eq!(found, json!({ "src/parser": used }));
}

#[test]
fn a_line_of_a_block_over_another_name_of_a_crate_is_entered_in_macro_text() {
    let consumer = peer(
        "macro_rules! call { ($one:expr) => { $one } }\npub fn run() -> u8 {\n\
         use peer as words;\nuse words::parse;\ncall!(parse::load()) }\n",
    );
    consumer.target("pub mod parse;\npub fn parse() -> u8 { 1 }\n");
    consumer.write("src/b/parse.rs", "pub fn load() -> u8 { 1 }\n");
    consumer.contract("src/b");
    let used = json!({"src/b": [
        "src/a/mod.rs:3 uses src/b/mod.rs",
        "src/a/mod.rs:4 uses src/b/parse.rs",
        "src/a/mod.rs:5 uses src/b/parse.rs",
    ]});
    assert_eq!(used_outside(&consumer, "src/a"), used);
}
