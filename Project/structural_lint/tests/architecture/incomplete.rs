use super::{Consumer, INCOMPLETE, Language, messages, rust};

const UNANALYZED: [(Language, &str, &str); 6] = [
    (
        Language::Python,
        "python: [importlib]",
        "from importlib import import_module as load\nvalue = load(\"b.api\").value\n",
    ),
    (
        Language::Python,
        "python: [importlib]",
        "import importlib as loader\nvalue = loader.import_module(\"b.api\").value\n",
    ),
    (
        Language::Python,
        "python: []",
        "load = __import__\nvalue = load(\"b.api\")\n",
    ),
    (
        Language::Rust,
        "rust: [std]",
        "#[generated]\npub fn run() -> i32 { 7 }\n",
    ),
    (
        Language::Rust,
        "rust: [std]",
        "#[derive(Generated)]\npub struct Value;\npub fn run() -> i32 { 7 }\n",
    ),
    (
        Language::Rust,
        "rust: [std]",
        "#![cfg_attr(feature=\"generated\", generated)]\npub fn run() -> i32 { 7 }\n",
    ),
];

#[test]
fn unanalyzed_loaders_and_attributes_cannot_pass() {
    for (language, external, source) in UNANALYZED {
        let consumer = Consumer::new(language);
        consumer.source(source);
        consumer.external(external);
        consumer.fails(INCOMPLETE);
    }
}

const UNKNOWN: [&str; 4] = [
    "pub mod far { pub use self::low::*;\nmod low { pub mod other {} } }\n\
     pub fn run() -> Vec<u8> { crate::a::far::Vec::new() }\n",
    "pub fn run() -> usize { use std::fs::*; use std::collections::*;\nlet _ = read(\"a\");\n\
     HashMap::<u8, u8>::new().len() }\n",
    "use crate::b::*;\npub fn run() -> u32 { self::std::process::id() }\n",
    "pub mod low { pub fn run() -> u32 { super::std::process::id() } }\n",
];

#[test]
fn a_rust_name_that_no_place_surely_gives_cannot_pass() {
    for source in UNKNOWN {
        rust(source).fails("unresolved Rust name");
    }
}

#[test]
fn an_included_file_expands_macros_as_its_module_does() {
    for (part, unknown) in [
        (
            "pub fn run() -> u8 { unknown!() }\n",
            "unresolved Rust name unknown;",
        ),
        (
            "#[derive(Unknown)] pub struct Own;\n",
            "unresolved Rust name Unknown;",
        ),
    ] {
        let consumer = rust("include!(\"part.rs\");\n");
        consumer.write("src/a/part.rs", part);
        consumer.fails(unknown);
    }
}

#[test]
fn unresolved_python_imports_are_incomplete_at_their_line() {
    for source in ["from missing.api import value\n", "from b.api import\n"] {
        let consumer = Consumer::new(Language::Python);
        consumer.source(source);
        let found = consumer.lint();
        let located = found.iter().any(|item| {
            let incomplete = item.message.contains(INCOMPLETE);
            item.level.blocking() && incomplete && item.line == Some(1)
        });
        assert!(located, "{:?}", messages(&found));
    }
}

#[test]
fn every_crate_root_is_reported_with_its_own_reason() {
    let consumer = Consumer::new(Language::Rust);
    consumer.write("src/one.rs", "mod first;\n");
    consumer.write("src/two.rs", "mod second;\n");
    consumer.contract("src");
    consumer.configure(
        "rust_roots: [src/lib.rs]\n",
        "rust_roots: [src/one.rs, src/lib.rs, src/two.rs]\n",
    );
    let found = consumer.located();
    let reasons = found.iter().filter(|(_, line, _)| *line == Some(1));
    let reasons = reasons.map(|(root, _, reason)| {
        let missing = ["first", "second"].map(|name| reason.contains(&format!("module {name}:")));
        (root.as_str(), missing)
    });
    let expected = [("src/one.rs", [true, false]), ("src/two.rs", [false, true])];
    assert_eq!(Vec::from_iter(reasons), expected, "{found:?}");
}

#[test]
fn nonexpanding_rust_metadata_remains_supported() {
    rust(
        "#![allow(dead_code)]\n#[inline]\n#[doc = \"API\"]\n\
         pub fn run() -> i32 { crate::b::value() }\n",
    )
    .passes();
}

// DECISION: D141
#[test]
fn incomplete_analysis_does_not_call_a_declared_external_unused() {
    let cases = [
        (
            Language::Python,
            "python: [unused_dep]",
            "src/a/api.py",
            "load = __import__\nvalue = load(\"b.api\")\n",
        ),
        (
            Language::Python,
            "python: [unused_dep]",
            "src/a/api.py",
            "from b.missing import value\n",
        ),
        (
            Language::Rust,
            "rust: [unused_dep]",
            "src/lib.rs",
            "pub mod a; pub mod b; pub mod missing;\n",
        ),
    ];
    for (language, external, path, source) in cases {
        let consumer = Consumer::new(language);
        consumer.write(path, source);
        consumer.external(external);
        consumer.fails(INCOMPLETE);
        let found = consumer.lint();
        let reported = messages(&found);
        let unused = reported.iter().any(|item| item.contains("unused_dep"));
        assert!(!unused, "{reported:?}");
    }
}
