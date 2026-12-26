use super::namesakes::outgoing;
use crate::structural_lint::tests::architecture::{declared, rust};
use serde_json::json;

const COUNT: &str = "use std::collections::HashMap;\n\
    pub fn count() -> usize { HashMap::<u8, u8>::new().len() }\n";
const FIRST: &str = "use super::HashMap;\n\
    pub fn first() -> usize { HashMap::<u8, u8>::new().len() }\n";
const SECOND: &str = "use super::HashMap;\n\
    pub fn second() -> usize { HashMap::<u8, u8>::new().len() }\n";

#[test]
fn files_that_take_an_external_name_back_from_their_entry_are_no_cycle() {
    for (opened, called) in [
        (
            "pub use words::*; pub use a::*; pub use b::*; pub use std::collections::*;",
            "count",
        ),
        (
            "pub use words::*; use a::*; use b::*; pub use std::collections::*;",
            "count",
        ),
        (
            "pub use words::*; pub use a::*; pub use b::*; use std::collections::*;",
            "count",
        ),
        (
            "pub use a::*; pub use b::*; pub use std::collections::*;",
            "first",
        ),
    ] {
        let entry = format!("mod a; mod b; mod words; {opened}\n");
        let directory = [
            ("src/parser/mod.rs", entry.as_str()),
            ("src/parser/words.rs", COUNT),
            ("src/parser/a.rs", FIRST),
            ("src/parser/b.rs", SECOND),
        ];
        let app = format!("pub fn run() -> usize {{ crate::parser::{called}() }}\n");
        let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
        assert_eq!(outgoing(&app, &directory), used, "{opened}");
    }
}

const CIRCLE: [&str; 8] = [
    "pub mod back { pub use super::inner::time; } ",
    "pub mod late { pub fn time() -> u32 { 2 } pub use std::*; pub use super::back::*; } ",
    "pub mod far { pub use super::late::time; } ",
    "pub mod near { pub use super::far::time; } ",
    "pub mod words { pub fn time() -> u32 { 1 } pub use super::near::*; } ",
    "pub mod inner { pub use super::words::time; } ",
    "pub mod outer { pub use super::inner::time; } ",
    "pub mod user { use super::outer::time; \
     pub fn run() -> u32 { time() + time::Duration::ZERO.subsec_nanos() } } ",
];

#[test]
fn a_circle_of_imports_means_the_same_in_any_order_of_its_modules() {
    let backward = CIRCLE.iter().rev().copied();
    for modules in [CIRCLE.concat(), String::from_iter(backward)] {
        let consumer = rust(&format!("{modules} pub fn run() -> u32 {{ user::run() }}"));
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
    }
}

#[test]
fn a_name_taken_from_a_file_that_opens_the_taker_is_no_cycle() {
    let consumer = rust(
        "pub mod reader { pub use std::*; pub use super::facade::*; fn time() {} } \
         pub mod facade { pub use super::reader::*; pub use super::reader::time; } \
         pub mod user { use super::facade::time as taken; \
         pub fn run() -> u32 { taken::Duration::ZERO.subsec_nanos() } }",
    );
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
}

#[test]
fn a_wide_entry_whose_files_take_names_back_is_followed_once() {
    let part = |index: usize| {
        let taken = [1, 7, 11, 13, 17, 19].map(|step| format!("Type{}", (index + step) % 100));
        let taken = taken.join(", ");
        format!(
            "mod part{index} {{ use super::{{{taken}}}; pub struct Type{index}; \
             pub fn made{index}() -> ({taken}) {{ ({taken}) }} }} pub use part{index}::*;\n"
        )
    };
    let parts = String::from_iter(Vec::from_fn(100, part));
    let consumer = rust(&format!("{parts} pub fn run() {{ made0(); }}"));
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
}

#[test]
fn an_import_named_as_its_crate_is_no_cycle() {
    for (name, source) in [
        (
            "anyhow",
            "use anyhow::{anyhow, Result}; pub fn run() -> Result<()> { Err(anyhow!(1)) }",
        ),
        (
            "log",
            "use log::log; pub fn run() { log!(log::Level::Info, \"yes\"); }",
        ),
        (
            "anyhow",
            "use anyhow::anyhow; pub use anyhow::Result; pub fn run() -> Result<()> { Err(anyhow!(1)) }",
        ),
        (
            "log",
            "pub use log::log; pub fn run() { log!(log::Level::Info, \"yes\"); }",
        ),
        (
            "serde_json",
            "use serde_json::{self, Value}; pub fn run() -> Value { serde_json::Value::Null }",
        ),
        (
            "serde_json",
            "use serde_json; pub fn run() -> serde_json::Value { serde_json::Value::Null }",
        ),
    ] {
        declared(&format!("[std, {name}]"), source).passes();
    }
}
