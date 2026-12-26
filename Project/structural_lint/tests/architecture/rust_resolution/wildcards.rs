use super::namesakes::outgoing;
use crate::structural_lint::tests::architecture::{INCOMPLETE, messages, rust};
use serde_json::json;

#[test]
fn an_external_name_behind_a_wildcard_does_not_hide_a_module_of_its_own() {
    let directory = [
        (
            "src/parser/mod.rs",
            "mod prelude;\npub mod io;\npub use prelude::*;\n",
        ),
        ("src/parser/prelude.rs", "pub use std::io;\n"),
        ("src/parser/io.rs", "pub fn run() -> u8 { 1 }\n"),
    ];
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/io.rs"]});
    assert_eq!(outgoing("pub use crate::parser::io;\n", &directory), used);
}

#[test]
fn wildcards_over_modules_that_a_later_wildcard_brings_are_followed() {
    let names = Vec::from_fn(12, |index| format!("part{index}"));
    let entry = names.iter().map(|name| format!("pub mod {name};\n"));
    let entry = String::from_iter(entry);
    let parts = names.iter().map(|name| {
        let path = format!("src/parser/{name}.rs");
        let deep = format!("pub mod {name}_deep {{ pub fn run() -> u8 {{ 1 }} }}");
        let text = format!("pub mod {name}_inner {{ {deep} }}\n");
        (path, text)
    });
    let parts = Vec::from_iter(parts);
    let mut directory = vec![("src/parser/mod.rs", entry.as_str())];
    directory.extend(
        parts
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    let globs = names.iter().map(|name| format!("use {name}::*; "));
    let app = format!(
        "use std::collections::*; use part11_inner::*; {}use crate::parser::*;\n\
         pub fn run() -> u8 {{ part11_deep::run() }}\n",
        String::from_iter(globs)
    );
    let found = outgoing(&app, &directory);
    let used = found["src/parser"].as_array().unwrap();
    let last = json!("src/app/mod.rs:2 uses src/parser/part11.rs");
    assert_eq!(used.last(), Some(&last), "{used:?}");
    assert_eq!(used.len(), names.len() + 2, "{used:?}");
}

#[test]
fn a_wildcard_brings_what_the_asking_code_can_see_through_it() {
    let closed = "mod tools { pub fn own() -> i32 { 1 } }";
    for (inner, called) in [
        ("use crate::prelude::*; use super::*;", "own"),
        ("use crate::prelude::*;", "value"),
    ] {
        let consumer = rust(&format!(
            "{closed} pub mod inner {{ {inner} pub fn run() -> i32 {{ tools::{called}() }} }}"
        ));
        let library = match called {
            "own" => "pub mod prelude { pub use crate::a::*; }",
            _ => "pub mod prelude { pub use crate::a::*; pub use crate::b::*; }",
        };
        consumer.target("pub mod tools { pub fn value() -> i32 { 7 } }\n");
        consumer.write("src/lib.rs", &format!("pub mod a; pub mod b; {library}\n"));
        consumer.compiles("src/lib.rs", &[]);
        let found = consumer.lint();
        let found = messages(&found);
        let complete = found.iter().all(|message| !message.contains(INCOMPLETE));
        assert!(complete, "{inner} {found:?}");
    }
}

#[test]
fn a_standard_macro_beside_a_wildcard_stays_external() {
    for wildcard in ["use super::*;", "use crate::b::*;"] {
        let consumer = rust(&format!(
            "pub fn format() -> i32 {{ 7 }} \
             pub mod inner {{ {wildcard} pub fn run() -> String {{ format!(\"{{}}\", 7) }} }}"
        ));
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
    }
}

#[test]
fn a_wildcard_over_a_generated_module_is_followed_to_the_generated_code() {
    let consumer = rust(
        "include!(concat!(env!(\"OUT_DIR\"), \"/parts.rs\")); use words::*; use lexer::*; \
         pub fn run() -> i32 { crate::b::value() }",
    );
    consumer.passes();
    consumer.cycles();
}
