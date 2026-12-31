use super::namesakes::{outgoing, used_outside};
use crate::structural_lint::tests::architecture::{
    Consumer, INCOMPLETE, Language, dependency_rules::measured, rust,
};
use crate::tests::{git, invoke};
use serde_json::json;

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

#[test]
fn an_included_file_may_hold_one_expression() {
    let parser = ("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n");
    let value = ("src/app/value.rs", "// the value\ncrate::parser::run()\n");
    let used = json!({"src/parser": ["src/app/value.rs:2 uses src/parser/mod.rs"]});
    for included in [
        "include!(\"value.rs\")",
        "::std::include!(\"value.rs\")",
        "vec![include!(\"value.rs\")][0]",
    ] {
        let app = format!("pub fn run() -> u8 {{ {included} }}\n");
        assert_eq!(outgoing(&app, &[parser, value]), used, "{included}");
    }
}

#[test]
fn a_project_that_needs_too_many_builds_is_incomplete() {
    for (systems, incomplete) in [(8, false), (40, true)] {
        let one = |number| format!("#[cfg(target_os = \"s{number}\")] pub fn run() {{}}\n");
        let consumer = rust(&String::from_iter((0..systems).map(one)));
        consumer.compiles("src/lib.rs", &[]);
        match incomplete {
            true => consumer.rejects("Rust conditional expansion is not analyzed"),
            false => consumer.passes(),
        }
    }
}

#[test]
fn a_closed_module_behind_a_wildcard_is_known_only_to_the_files_beside_it() {
    let beside = "pub fn go() -> u8 { crate::part::words::run() }\n";
    for (root, far) in [
        ("mod a;\npub mod b;\npub use a::*;\n", ""),
        ("mod a;\npub mod b;\npub use a::*;\n", beside),
        ("mod a;\npub mod b;\npub use a::part;\n", ""),
        ("mod a;\npub mod b;\npub use a::part;\n", beside),
    ] {
        let consumer = rust("pub mod part;\n");
        consumer.write("src/lib.rs", root);
        consumer.write("src/a/part/mod.rs", "mod words;\npub mod lexer;\n");
        consumer.write("src/a/part/words.rs", "pub fn run() -> u8 { 1 }\n");
        consumer.write("src/a/part/lexer/mod.rs", beside);
        consumer.target(far);
        for directory in ["src/a", "src/a/part", "src/a/part/lexer"] {
            consumer.contract(directory);
        }
        let open = far.is_empty();
        if open {
            consumer.compiles("src/lib.rs", &[]);
            consumer.passes();
        } else {
            consumer.rejects("unresolved Rust name crate::part::words::run");
        }
        let used = ["src/a/part/lexer/mod.rs:1 uses src/a/part/words.rs"];
        let found = used_outside(&consumer, "src/a/part/lexer");
        assert_eq!(found, json!({ "src/a/part": used }), "{root}");
    }
}

#[test]
fn an_outside_crate_that_the_root_opens_counts_on_the_root() {
    for (root, app) in [
        ("pub use std as own;", "use crate::own::fmt::Debug;"),
        ("pub use std::fmt as own;", "use crate::own::Debug;"),
        (
            "#[cfg(unix)] extern crate core as own; #[cfg(windows)] use std as own;",
            "use crate::own::fmt::Debug;",
        ),
    ] {
        let consumer = rust(&format!("{app}\npub fn run(_: &dyn Debug) {{}}\n"));
        consumer.write("src/lib.rs", &format!("{root}\npub mod a;\npub mod b;\n"));
        consumer.compiles("src/lib.rs", &[]);
        let used = json!({"src": ["src/a/mod.rs:1 uses src/lib.rs"]});
        assert_eq!(used_outside(&consumer, "src/a"), used, "{root}");
    }
}

#[test]
fn a_closed_module_does_not_come_through_a_wildcard_with_the_function_of_its_name() {
    for import in ["use crate::facade::own;", "use crate::facade::*;"] {
        let ask = format!(
            "use crate::far as own;\npub fn run() -> u8 {{\n{import}\nown() + own::go() }}\n"
        );
        let consumer = measured(
            Language::Rust,
            "file-cycle",
            &[
                (
                    "src/lib.rs",
                    "pub mod facade;\npub mod far;\npub mod low;\n",
                ),
                ("src/facade/mod.rs", "pub use crate::low::*;\n"),
                ("src/far/mod.rs", "pub fn go() -> u8 { 1 }\n"),
                (
                    "src/low/mod.rs",
                    "mod n;\npub mod ask;\npub use n as own;\npub fn n() -> u8 { 1 }\n",
                ),
                (
                    "src/low/n.rs",
                    "pub fn go() -> u16 { super::ask::run().into() }\n",
                ),
                ("src/low/ask.rs", &ask),
            ],
        );
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(summaries(&consumer), [CYCLE], "{import}");
        let expected = json!({
            "src/facade": ["src/low/ask.rs:3 uses src/facade/mod.rs"],
            "src/far": ["src/low/ask.rs:1 uses src/far/mod.rs", "src/low/ask.rs:4 uses src/far/mod.rs"],
        });
        assert_eq!(used_outside(&consumer, "src/low"), expected, "{import}");
    }
}

#[test]
fn a_file_that_a_caller_names_to_an_own_macro_counts_at_the_call() {
    let of_the_macro = "src/a/mod.rs:1 uses src/b/mod.rs";
    for (name, file, used) in [
        (
            "data.txt",
            "src/a/data.txt",
            json!({"src/b": [of_the_macro]}),
        ),
        (
            "../c/data.txt",
            "src/c/data.txt",
            json!({"src/b": [of_the_macro], "src/c": ["src/a/mod.rs:1 uses src/c/data.txt"]}),
        ),
    ] {
        let consumer = rust(&format!(
            "pub fn run() -> usize {{ text!(\"{name}\").len() }}\n"
        ));
        consumer.write("src/lib.rs", "#[macro_use] pub mod b;\npub mod a;\n");
        consumer.target("macro_rules! text { ($name:literal) => { include_str!($name) } }\n");
        consumer.write("src/c/data.txt", "");
        consumer.write(file, "content");
        for directory in ["src/c", "src/a", "src"] {
            consumer.contract(directory);
        }
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
        assert_eq!(used_outside(&consumer, "src/a"), used, "{name}");
        assert_eq!(used_outside(&consumer, "src/b"), json!({}), "{name}");
    }
}
