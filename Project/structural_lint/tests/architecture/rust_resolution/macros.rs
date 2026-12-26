use super::namesakes::outgoing;
use crate::structural_lint::tests::architecture::{INCOMPLETE, declared};
use serde_json::json;

const REACHING: [(&str, &str); 7] = [
    (
        "[std]",
        "pub fn run() -> i32 { assert!(crate::b::value() == 7); 7 }",
    ),
    (
        "[std]",
        "pub fn run() -> i32 { assert_eq!(format!(\"{}\", crate::b::value()), \"7\"); 7 }",
    ),
    (
        "[std]",
        "use crate::b as format; \
             pub fn run() -> i32 { assert_eq!(format!(\"{}\", format::value()), \"7\"); 7 }",
    ),
    (
        "[std, anyhow]",
        "use anyhow::ensure; pub fn run() { ensure!(crate::b::value() == 7); }",
    ),
    (
        "[std, serde_json]",
        "use serde_json::json; \
             pub fn run() { let _ = json!({\"key\": [crate::b::value()]}); }",
    ),
    (
        "[std]",
        "macro_rules! value { ($x:expr) => { $crate::b::value() + $x }; } \
             pub fn run() -> i32 { value!(0) }",
    ),
    (
        "[std]",
        "macro_rules! make { ($name:ident) => { pub struct $name; \
             impl $name { pub fn get() -> i32 { crate::b::value() } } }; } \
             make!(Made); pub fn run() -> i32 { self::Made::get() }",
    ),
];

#[test]
fn macro_arguments_and_definitions_reach_local_items() {
    for (external, source) in REACHING {
        let consumer = declared(external, source);
        consumer.passes();
        consumer.cycles();
    }
}

// DECISION: D136
#[test]
fn macros_imported_from_external_crates_stay_external() {
    for source in [
        "use custom::assert; pub fn run() { assert!(true); }",
        "use custom::*; pub fn run() { assert!(true); }",
    ] {
        declared("[std, custom]", source).passes();
    }
}

#[test]
fn macros_of_unknown_provenance_are_incomplete() {
    for source in [
        "pub fn run() { generate!(crate::b::value()); }",
        "pub fn run() { use custom::assert; assert!(true); }",
        "pub fn run() { assert!({ use custom::assert; assert!(true); true }); }",
    ] {
        declared("[std, anyhow, serde_json, custom]", source).fails(INCOMPLETE);
    }
}

// DECISION: D136
#[test]
fn a_macro_body_names_the_module_before_colons() {
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod count;\npub use count::count;\n",
        ),
        (
            "src/parser/count.rs",
            "pub const LIMIT: u8 = 1;\n\
             pub fn count<T>() -> u8 { 1 }\n",
        ),
    ];
    let named = "macro_rules! take { ($name:ident) => { $crate::parser::count::$name } }\n\
        pub fn run() -> u8 { take!(LIMIT) }\n";
    let typed = "macro_rules! take { () => { $crate::parser::count::<u8>() } }\n\
        pub fn run() -> u8 { take!() }\n";
    for (app, file) in [(named, "src/parser/count.rs"), (typed, "src/parser/mod.rs")] {
        let used = json!({"src/parser": [format!("src/app/mod.rs:1 uses {file}")]});
        assert_eq!(outgoing(app, &directory), used, "{app}");
    }
}

// DECISION: D136
#[test]
fn a_macro_body_names_what_the_place_of_its_call_can_see() {
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod facade;\nmod lexer;\nmod words;\n",
        ),
        (
            "src/parser/facade.rs",
            "pub use super::words::*;\npub use super::lexer::*;\n",
        ),
        (
            "src/parser/lexer.rs",
            "pub mod tools { pub fn run() -> u8 { 1 } }\n",
        ),
        (
            "src/parser/words.rs",
            "mod tools { pub fn run() -> u8 { 2 } }\npub fn other() -> u8 { tools::run() }\n",
        ),
    ];
    let closed = "macro_rules! note { ($e:expr) => { $crate::app::inner::write($e) } }\n\
        pub mod inner { fn write(value: u8) -> u8 { value } pub fn run() -> u8 { note!(1) } }\n";
    assert_eq!(outgoing(closed, &directory), json!({}));
    let open = "macro_rules! note { () => { $crate::parser::facade::tools::run() } }\n\
        pub fn run() -> u8 { note!() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/lexer.rs"]});
    assert_eq!(outgoing(open, &directory), used);
}
