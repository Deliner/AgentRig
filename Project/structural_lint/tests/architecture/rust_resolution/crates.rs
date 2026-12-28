use super::namesakes::{outgoing, outgoing_of, used_outside};
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::{Consumer, declared, rust};
use serde_json::json;
use std::fs;

const ROOTS: &str = "rust_roots: [src/lib.rs, src/b/mod.rs]";
const PEER: &str = "peer: src/b/mod.rs";

const HIDDEN: [(fn(&Consumer), &str); 7] = [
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

fn peer(source: &str) -> Consumer {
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
    let app = "extern crate self as own;\npub fn run() -> u8 { own::parser::run() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:2 uses src/parser/mod.rs"]});
    let library = "pub mod app;\npub mod parser;\n";
    assert_eq!(outgoing_of(library, app, &parser), used, "{app}");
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

#[test]
fn a_ban_holds_where_the_root_gives_a_crate_the_name_of_another() {
    let used = "pub fn run(value: [u8; 2]) { std::mem::forget(value) }\n";
    for named in [
        "extern crate core as std;",
        "#[cfg(unix)] extern crate core as std; #[cfg(windows)] extern crate std;",
        "#[cfg(windows)] extern crate core as std; #[cfg(unix)] extern crate std;",
        "#[cfg(unix)] extern crate std; #[cfg(windows)] extern crate core as std;",
    ] {
        let consumer = declared("[std, core]", used);
        let library = format!("#![no_std]\n{named}\npub mod a;\npub mod b;\n{used}");
        consumer.write("src/lib.rs", &library);
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["std::mem::forget"]);
        assert_eq!(
            found,
            ["1 std::mem::forget", "5 std::mem::forget"],
            "{named}"
        );
    }
}

#[test]
fn a_ban_holds_for_each_crate_that_a_condition_gives_one_name() {
    let source = "pub fn run(value: [u8; 2]) { imp::mem::forget(value) }\n";
    let near = "#[cfg(unix)] extern crate core as imp;";
    let far = "#[cfg(not(unix))] extern crate std as imp;";
    for lines in [[near, far], [far, near]] {
        for banned_path in ["core::mem::forget", "std::mem::forget"] {
            let consumer = declared("[std, core]", source);
            let library = format!("{}\npub mod a;\npub mod b;\n", lines.join("\n"));
            consumer.write("src/lib.rs", &library);
            consumer.compiles("src/lib.rs", &[]);
            let found = banned(&consumer, &[banned_path]);
            assert_eq!(found, [format!("1 {banned_path}")], "{library}");
        }
    }
}

#[test]
fn a_ban_knows_what_a_wildcard_of_a_local_crate_brings() {
    let inside = "use std::process::*;\npub fn run() -> u32 { use peer::*; id() }\n";
    let above = "use peer::*;\npub fn run() -> u32 { id() }\n";
    for (source, opened, expected) in [
        (inside, "pub fn id() -> u32 { 7 }\n", Vec::new()),
        (above, "pub fn id() -> u32 { 7 }\n", Vec::new()),
        (
            inside,
            "pub fn value() -> u32 { 7 }\n",
            vec!["2 std::process::id"],
        ),
        (
            above,
            "pub use std::process::*;\n",
            vec!["2 std::process::id"],
        ),
    ] {
        let consumer = peer(source);
        consumer.external("rust: [std, peer]");
        consumer.target(opened);
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        let found = banned(&consumer, &["std::process::id"]);
        assert_eq!(found, expected, "{source}{opened}");
    }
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
