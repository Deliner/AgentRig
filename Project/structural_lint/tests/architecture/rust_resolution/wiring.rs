use crate::structural_lint::tests::architecture::{Consumer, INCOMPLETE, Language, rust};
use crate::tests::{git, invoke};

const CYCLE: &str = "directory dependency cycle";
const INCLUDES: [(&str, &str, Option<&str>); 4] = [
    (
        "include!(\"api.rs\");\n",
        "pub use child::consume;\n",
        Some(CYCLE),
    ),
    (
        "include!(concat!(env!(\"OUT_DIR\"), \"/gen.rs\"));\n",
        "pub use child::Value;\n",
        None,
    ),
    ("include!(\"absent.rs\");\n", "", Some("incomplete")),
    (
        "include!(concat!(\"api\", \".rs\"));\n",
        "",
        Some("incomplete"),
    ),
];

fn parent(addition: &str) -> Consumer {
    let consumer = Consumer::empty(Language::Rust);
    let library = format!("pub mod child;\npub struct Shared;\n{addition}");
    consumer.write("src/lib.rs", &library);
    consumer.write("src/child/mod.rs", "pub fn consume(_: crate::Shared) {}\n");
    consumer.contract("src");
    consumer.contract("src/child");
    consumer
}

fn summaries(consumer: &Consumer) -> Vec<String> {
    let summary = |message: &str| {
        let head = message.split(':').next().unwrap();
        head.split(" src/").next().unwrap().to_owned()
    };
    let located = consumer.located();
    located
        .iter()
        .map(|(_, _, message)| summary(message))
        .collect()
}

#[test]
fn module_declaration_does_not_invent_use_cycles() {
    for (addition, expected) in [
        ("", vec![]),
        ("pub fn run() { child::consume(Shared); }\n", vec![CYCLE]),
        ("pub use child::consume;\n", vec![CYCLE]),
    ] {
        let consumer = parent(addition);
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(summaries(&consumer), expected);
    }
}

// DECISION: D136
#[test]
fn source_includes_compose_the_including_module() {
    for (include, usage, expected) in INCLUDES {
        let consumer = parent(usage);
        consumer.write("src/child/mod.rs", include);
        let literal = expected == Some(CYCLE);
        if literal {
            consumer.write("src/child/api.rs", "pub fn consume(_: crate::Shared) {}\n");
        }
        consumer.contract("src/child");
        match expected {
            Some(expected) => consumer.fails(expected),
            None => consumer.passes(),
        }
    }
}

#[test]
fn explicit_module_path_outside_crate_directory_is_measured() {
    let consumer = Consumer::empty(Language::Rust);
    consumer.configure("[src, 'src/**']", "[src, 'src/**', shared, 'shared/**']");
    consumer.write("shared/api.rs", "pub fn value() -> i32 { 42 }\n");
    consumer.write(
        "src/lib.rs",
        "#[path = \"../shared/api.rs\"] mod shared;\npub fn run() -> i32 { shared::value() }\n",
    );
    consumer.contract("src");
    consumer.contract("shared");
    consumer.passes();
    consumer.write(
        "shared/api.rs",
        "pub fn value() -> i32 { 42 }\npub use crate::run as back;\n",
    );
    consumer.fails(CYCLE);
}

#[test]
fn visibility_path_is_not_a_dependency() {
    for (body, expected) in [("7", vec![]), ("crate::a::seven()", vec![CYCLE])] {
        let consumer = Consumer::empty(Language::Rust);
        consumer.write("src/lib.rs", "pub mod a;\n");
        consumer.write(
            "src/a/mod.rs",
            "pub mod b;\npub fn seven() -> i32 { 7 }\npub fn run() -> i32 { b::value() }\n",
        );
        let inner = format!("pub(in crate::a) fn value() -> i32 {{ {body} }}\n");
        consumer.write("src/a/b/mod.rs", &inner);
        for directory in ["src/a/b", "src/a", "src"] {
            consumer.contract(directory);
        }
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(summaries(&consumer), expected);
    }
}

const EMBEDDED: [&str; 4] = [
    "include_str!(\"../b/data.txt\")",
    "include_bytes!(r#\"../b/data.txt\"#)",
    "text!(\"../b/data.txt\")",
    "format!(\"{}\", include_str!(\"../b/data.txt\"))",
];

#[test]
fn embedded_resources_are_edges_to_their_directory() {
    for expression in EMBEDDED {
        let consumer = rust(&format!(
            "use std::include_str as text; pub fn run() -> i32 {{ {expression}.len() as i32 }}"
        ));
        consumer.write("src/b/data.txt", "content");
        consumer.contract("src/b");
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
        consumer.cycles();
    }
}

#[test]
fn unverified_resource_targets_are_incomplete() {
    for argument in [
        "\"../b/missing.txt\"",
        "concat!(\"../b/\", \"data.txt\")",
        "\"../../../outside.txt\"",
    ] {
        rust(&format!(
            "pub fn run() {{ let _ = include_str!({argument}); }}"
        ))
        .fails(INCOMPLETE);
    }
}

#[test]
fn ignored_resource_targets_are_incomplete() {
    let consumer = rust("pub fn run() { let _ = include_str!(\"../b/data.txt\"); }");
    consumer.write("src/b/data.txt", "content");
    consumer.write(".gitignore", "src/b/data.txt\n");
    git(&consumer.root, &["init", "-q"]);
    let result = invoke(&consumer.root, &["lint", "--config", "lint.yaml", "--json"]);
    assert_eq!(result.code, Some(1), "{}", result.output());
    assert!(result.stdout.contains(INCOMPLETE), "{}", result.stdout);
}
