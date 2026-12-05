use super::{Consumer, Language, described};
use crate::shared::testing::tests::invoke;
use serde_json::{Value, json};
use std::fs;

const WIDE: &str = "pub fn wide() -> i32 { crate::b::value() + crate::c::value() }\n";
const HUB: &str = "src/hub/architecture.yaml";
const SEVEN: [&str; 7] = ["p0", "p1", "p2", "p3", "p4", "p5", "p6"];
const TEST_ONLY_USERS: [(&str, &str); 7] = [
    (
        "src/hub/mod.rs",
        "pub mod base;\npub fn value() -> i32 { base::value() }\n",
    ),
    ("src/hub/base/mod.rs", "pub fn value() -> i32 { 7 }\n"),
    ("src/a/mod.rs", "#[cfg(test)]\nmod tests;\n"),
    ("src/a/tests/mod.rs", "use crate::hub::value;\n"),
    (
        "src/b/mod.rs",
        "#[cfg(test)]\nmod tests {\n    use crate::hub::value;\n}\n",
    ),
    (
        "src/c/mod.rs",
        "#[cfg(test)]\n#[path = \"tests/check.rs\"]\nmod check;\n",
    ),
    ("src/c/tests/check.rs", "use crate::hub::value;\n"),
];

fn python_hub(packages: usize, filename: &str) -> Consumer {
    let consumer = Consumer::empty(Language::Python);
    let names = Vec::from_fn(packages, |index| format!("p{index}"));
    let mut imports = String::new();
    for name in &names {
        consumer.write(
            &format!("src/{name}/api.py"),
            "def value():\n    return 1\n",
        );
        consumer.contract(&format!("src/{name}"));
        imports += &format!("import {name}.api\n");
    }
    consumer.write(&format!("src/hub/{filename}"), &imports);
    consumer.contract("src/hub");
    consumer.contract("src");
    consumer
}

fn shared_hub() -> Consumer {
    let consumer = Consumer::empty(Language::Python);
    consumer.write("src/base/api.py", "def value():\n    return 1\n");
    consumer.contract("src/base");
    consumer.write("src/hub/api.py", "import base.api\n");
    consumer.contract("src/hub");
    for name in SEVEN {
        consumer.write(&format!("src/{name}/use.py"), "\nimport hub.api\n");
        consumer.contract(&format!("src/{name}"));
    }
    consumer.contract("src");
    consumer
}

fn located(consumer: &Consumer, separator: &str) -> Vec<(String, Option<usize>, String)> {
    let summary = |message: String| message.split(separator).next().unwrap().to_owned();
    consumer
        .located()
        .into_iter()
        .map(|(path, line, message)| (path, line, summary(message)))
        .collect()
}

pub(super) fn edges(consumer: &Consumer, args: &[&str]) -> String {
    let command = [&["lint-edges", "--config", "lint.yaml"], args].concat();
    let result = invoke(&consumer.root, &command);
    assert_eq!(result.code, Some(0), "{}", result.output());
    result.stdout
}

fn measured(consumer: &Consumer, directory: &str) -> Value {
    serde_json::from_str(&edges(consumer, &[directory, "--json"])).unwrap()
}

// DECISION: D079
// DECISION: D142
#[test]
fn dependents_limit_names_each_dependent_with_an_edge() {
    let named = SEVEN.map(|name| format!("src/{name} (src/{name}/use.py:2 uses src/hub/api.py)"));
    let expected = format!(
        "directory is depended on by 7 other directories (limit 6): {}",
        named.join(", ")
    );
    assert_eq!(
        located(&shared_hub(), "; "),
        [(HUB.to_owned(), None, expected)]
    );
}

// DECISION: D143
#[test]
fn edges_command_lists_the_edges_the_limit_counts() {
    let consumer = shared_hub();
    let used = |name: &str| json!([format!("src/{name}/use.py:2 uses src/hub/api.py")]);
    let incoming: Value = SEVEN
        .map(|name| (format!("src/{name}"), used(name)))
        .into_iter()
        .collect();
    let expected = json!({"path": "src/hub", "rules": [{"id": "architecture",
        "incoming": incoming,
        "outgoing": {"src/base": ["src/hub/api.py:1 uses src/base/api.py"]}}]});
    assert_eq!(measured(&consumer, "src/hub"), expected);
    consumer.fails("depended on by 7 other directories");
    let p0 = measured(&consumer, "src/p0");
    assert_eq!(p0["rules"][0]["outgoing"], json!({"src/hub": used("p0")}));
    let text = edges(&consumer, &["src/hub"]);
    let listed =
        "  incoming: 7 directories\n    src/p0\n      src/p0/use.py:2 uses src/hub/api.py\n";
    assert!(text.contains(listed), "{text}");
    let unselected = invoke(
        &consumer.root,
        &["lint-edges", "--config", "lint.yaml", "docs"],
    );
    assert_ne!(unselected.code, Some(0));
    assert!(
        unselected.stderr.contains("selects docs as a directory"),
        "{}",
        unselected.stderr
    );
}

// DECISION: D146
#[test]
fn dependents_limit_counts_only_production_uses() {
    let consumer = production_and_test_users();
    let named = SEVEN.map(|name| format!("src/{name} ({})", production(name)));
    let expected = format!(
        "directory is depended on by 7 other directories (limit 6): {}",
        named.join(", ")
    );
    assert_eq!(located(&consumer, "; "), [(HUB.to_owned(), None, expected)]);
    let incoming: Value = SEVEN
        .map(|name| (format!("src/{name}"), json!([production(name)])))
        .into_iter()
        .collect();
    let hub = measured(&consumer, "src/hub");
    assert_eq!(hub["rules"][0]["incoming"], incoming);
}

fn production(name: &str) -> String {
    format!("src/{name}/mod.rs:1 uses src/hub/mod.rs")
}

fn production_and_test_users() -> Consumer {
    let consumer = Consumer::empty(Language::Rust);
    for (path, text) in TEST_ONLY_USERS {
        consumer.write(path, text);
    }
    let mut root = String::from("pub mod hub; pub mod a; pub mod b; pub mod c;\n");
    for name in SEVEN {
        let user = "pub fn run() -> i32 { crate::hub::value() }\n";
        consumer.write(&format!("src/{name}/mod.rs"), user);
        consumer.contract(&format!("src/{name}"));
        root += &format!("pub mod {name};\n");
    }
    consumer.write("src/lib.rs", &root);
    for directory in [
        "src/hub/base",
        "src/hub",
        "src/a/tests",
        "src/a",
        "src/b",
        "src/c/tests",
        "src/c",
        "src",
    ] {
        consumer.contract(directory);
    }
    consumer
}

fn widely_used(entry: &str, users: usize) -> Consumer {
    let consumer = Consumer::empty(Language::Rust);
    let names = Vec::from_fn(users, |index| format!("d{index}"));
    let mut root = String::from("pub mod base;\npub mod shared;\n");
    for name in &names {
        let path = format!("src/{name}/mod.rs");
        consumer.write(&path, "use crate::shared;\n");
        consumer.contract(&format!("src/{name}"));
        root += &format!("pub mod {name};\n");
    }
    consumer.write("src/lib.rs", &root);
    consumer.write("src/base/mod.rs", "pub fn value() -> i32 { 1 }\n");
    consumer.write("src/shared/leaf/mod.rs", "pub fn value() -> i32 { 2 }\n");
    consumer.write("src/shared/mod.rs", entry);
    for directory in ["src/base", "src/shared/leaf", "src/shared", "src"] {
        consumer.contract(directory);
    }
    consumer
}

// DECISION: D259
#[test]
fn a_directory_that_depends_on_no_other_has_no_dependents_limit() {
    let own = "pub mod leaf;\npub fn value() -> i32 { 3 }\n";
    for entry in [own, "pub mod leaf;\n"] {
        let consumer = widely_used(entry, 20);
        let incoming = &measured(&consumer, "src/shared")["rules"][0]["incoming"];
        assert_eq!(incoming.as_object().unwrap().len(), 20, "{entry}");
        consumer.passes();
    }
}

// DECISION: D259
#[test]
fn a_directory_that_depends_on_another_is_limited_to_six_dependents() {
    let elsewhere = "pub mod leaf;\npub fn value() -> i32 { crate::base::value() }\n";
    let below = "pub mod leaf;\npub fn value() -> i32 { leaf::value() }\n";
    for entry in [elsewhere, below] {
        let over = "directory is depended on by 7 other directories (limit 6)";
        let contract = "src/shared/architecture.yaml".to_owned();
        assert_eq!(
            located(&widely_used(entry, 7), ": "),
            [(contract, None, over.to_owned())],
            "{entry}"
        );
        widely_used(entry, 6).passes();
    }
}

// DECISION: D121
#[test]
fn fan_out_default_budget_flags_files_above_ten_directories() {
    python_hub(10, "api.py").passes();
    let over = "file uses 11 other project directories (budget 10)";
    assert_eq!(
        located(&python_hub(11, "api.py"), ":"),
        [("src/hub/api.py".to_owned(), None, over.to_owned())]
    );
}

// DECISION: D121
#[test]
fn fan_out_exempts_python_main_entry_point() {
    python_hub(11, "__main__.py").passes();
}

// DECISION: D121
#[test]
fn fan_out_setting_flags_wide_files_but_not_crate_roots() {
    let over = "file uses 2 other project directories (budget 1): src/b, src/c";
    for (hub, expected) in [("src/a/mod.rs", vec![over]), ("src/lib.rs", vec![])] {
        let consumer = Consumer::new(Language::Rust);
        consumer.write("src/c/mod.rs", "pub fn value() -> i32 { 3 }\n");
        consumer.write("src/lib.rs", "pub mod a; pub mod b; pub mod c;\n");
        let source = fs::read_to_string(consumer.root.join(hub)).unwrap();
        consumer.write(hub, &(source + WIDE));
        consumer.contract("src/c");
        consumer.contract("src");
        let setting = "rust_roots: [src/lib.rs]\n      fan_out: 1\n";
        consumer.configure("rust_roots: [src/lib.rs]\n", setting);
        let expected: Vec<_> = expected
            .into_iter()
            .map(|message| (hub.to_owned(), None, message.to_owned()))
            .collect();
        assert_eq!(located(&consumer, ";"), expected);
    }
    assert!(described()["architecture"].get("fan_out").is_some());
}
