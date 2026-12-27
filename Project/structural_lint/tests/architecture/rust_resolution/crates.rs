use super::namesakes::{outgoing_of, used_outside};
use crate::structural_lint::tests::architecture::{Consumer, rust};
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
