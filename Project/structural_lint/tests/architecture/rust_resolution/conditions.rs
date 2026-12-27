use super::namesakes::{outgoing, outgoing_of};
use serde_json::{Value, json};

const CLOSED: [&str; 8] = [
    "#[cfg(test)] /* only a test */ mod token { pub fn size() -> u8 { 0 } }",
    "mod token { #![cfg(test)] pub fn size() -> u8 { 0 } }",
    "#[cfg_attr(unix, cfg(test))] #[cfg_attr(windows, cfg(test))] mod token { pub fn size() -> u8 { 0 } }",
    "#[cfg(test)] mod token { pub fn size() -> u8 { 0 } }",
    "#[cfg(test)] struct token; #[cfg(test)] impl token { fn size() -> u8 { 0 } }",
    "#[cfg(test)] use self::words::token;",
    "#[cfg(test)] use self::words::*;",
    "#[cfg(feature = \"fast\")] #[allow(unused_imports)] use self::words::token;",
];
const OPEN: [&str; 3] = [
    "pub use self::lexer::*;",
    "#[cfg(not(test))] pub use self::lexer::*;",
    "pub use self::lexer::far::*;",
];

const BEHIND_A_CLOSED_WILDCARD: [&str; 4] = [
    "#[cfg(test)] pub mod token { pub fn size() -> u8 { 2 } }",
    "#[cfg(test)] pub struct token; #[cfg(test)] impl token { pub fn size() -> u8 { 2 } }",
    "mod deep { pub mod token {} }\n#[cfg(test)] pub use self::deep::token;",
    "mod deep { pub mod token {} }\n#[cfg(test)] pub use self::deep::*;",
];

fn beside(entry: &str) -> [(&str, &str); 4] {
    let given = "pub mod token { pub fn size() -> u8 { 1 } }\npub mod far;\n";
    [
        ("src/parser/mod.rs", entry),
        (
            "src/parser/words.rs",
            "pub mod token { pub fn size() -> u8 { 2 } }\n",
        ),
        ("src/parser/lexer/mod.rs", given),
        ("src/parser/lexer/far.rs", "pub use super::token;\n"),
    ]
}

fn used(line: usize) -> Value {
    json!(format!(
        "src/app/mod.rs:{line} uses src/parser/lexer/mod.rs"
    ))
}

#[test]
fn a_closed_name_under_a_condition_hides_no_open_one() {
    for open in OPEN {
        for closed in CLOSED {
            let entry = format!("mod lexer; mod words;\n{closed}\n{open}\n");
            let app = "pub fn run() -> u8 { crate::parser::token::size() }\n";
            let found = outgoing(app, &beside(&entry));
            assert_eq!(found, json!({ "src/parser/lexer": [used(1)] }), "{entry}");
        }
    }
}

#[test]
fn a_closed_name_under_a_condition_hides_no_open_one_from_a_wildcard() {
    let library = "pub mod app; pub mod facade; pub mod parser;\n";
    for open in OPEN {
        for closed in CLOSED {
            let entry = format!("mod lexer; mod words;\n{closed}\n{open}\n");
            let facade = [("src/facade/mod.rs", "pub use crate::parser::*;\n")];
            let directories = [&facade[..], &beside(&entry)].concat();
            let app = "use crate::facade::*;\npub fn run() -> u8 { token::size() }\n";
            let expected = json!({
                "src/facade": ["src/app/mod.rs:1 uses src/facade/mod.rs"],
                "src/parser/lexer": [used(2)],
            });
            assert_eq!(outgoing_of(library, app, &directories), expected, "{entry}");
        }
    }
}

#[test]
fn a_name_under_a_condition_behind_a_closed_wildcard_hides_no_open_one() {
    let entry = "mod lexer; mod words;\nuse self::words::*;\npub use self::lexer::*;\n";
    let app = "pub fn run() -> u8 { crate::parser::token::size() }\n";
    let token = "pub mod token { pub fn size() -> u8 { 1 } }\n";
    for words in BEHIND_A_CLOSED_WILDCARD {
        let directories = [
            ("src/parser/mod.rs", entry),
            ("src/parser/words.rs", words),
            ("src/parser/lexer/mod.rs", token),
        ];
        let expected = json!({ "src/parser/lexer": [used(1)] });
        assert_eq!(outgoing(app, &directories), expected, "{words}");
    }
}

#[test]
fn a_closed_file_under_its_own_condition_hides_no_open_name() {
    let app = "pub fn run() -> u8 { crate::parser::token::size() }\n";
    for declared in ["mod token;", "#[path = \"token.rs\"] mod token;"] {
        let entry = format!("mod lexer; mod words;\n{declared}\npub use self::lexer::*;\n");
        let token = "#![cfg(test)]\npub fn size() -> u8 { 0 }\n";
        let directories = [&beside(&entry)[..], &[("src/parser/token.rs", token)]].concat();
        let expected = json!({ "src/parser/lexer": [used(1)] });
        assert_eq!(outgoing(app, &directories), expected, "{entry}");
    }
}

#[test]
fn an_item_answers_beside_an_import_that_no_condition_excludes_or_that_brings_no_type() {
    let library = "pub mod app; pub mod words; pub mod parser;\n";
    let declared = |first: &str, second: &str, import: &str| {
        format!(
            "{first} {import}\n{second} pub struct matches;\n\
             {second} impl matches {{ pub fn size() -> u8 {{ 1 }} }}\n"
        )
    };
    let (fast, plain) = (
        "#[cfg(feature = \"fast\")]",
        "#[cfg(not(feature = \"fast\"))]",
    );
    let app = "pub fn run() -> u8 { crate::words::matches::size() }\n";
    let expected = json!({"src/words": ["src/app/mod.rs:1 uses src/words/mod.rs"]});
    for words in [
        declared("", "", "pub use std::matches;"),
        declared(fast, "", "pub use std::matches;"),
        declared("", plain, "pub use std::matches;"),
        declared(fast, plain, "pub use crate::parser::matches;"),
    ] {
        let directories = [
            ("src/words/mod.rs", words.as_str()),
            ("src/parser/mod.rs", "pub fn matches() -> u8 { 1 }\n"),
        ];
        assert_eq!(outgoing_of(library, app, &directories), expected, "{words}");
    }
}

#[test]
fn a_closed_module_without_a_condition_hides_the_open_one_beside_it() {
    let library = "pub mod app; pub mod parser; pub mod words;\n";
    let token = "pub mod token { pub fn size() -> u8 { 1 } }\n";
    let app = "use crate::parser::*;\nuse crate::words::*;\n\
        pub fn run() -> u8 { token::size() + other() }\n";
    let expected = json!({
        "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
        "src/words": [
            "src/app/mod.rs:2 uses src/words/mod.rs",
            "src/app/mod.rs:3 uses src/words/mod.rs",
        ],
    });
    for attribute in ["", "#[allow(dead_code)]"] {
        let entry = format!(
            "mod lexer;\n{attribute} mod token {{ pub fn size() -> u8 {{ 0 }} }}\n\
             pub use self::lexer::*;\npub fn other() -> u8 {{ token::size() }}\n"
        );
        let directories = [
            ("src/parser/mod.rs", entry.as_str()),
            ("src/parser/lexer.rs", token),
            ("src/words/mod.rs", token),
        ];
        let found = outgoing_of(library, app, &directories);
        assert_eq!(found, expected, "{entry}");
    }
}

#[test]
fn a_type_under_one_condition_is_open_beside_a_closed_module_under_the_other() {
    let app = "pub fn run() -> u8 { crate::parser::token::size() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    for open in [
        "pub struct token; #[cfg(not(test))] impl token { pub fn size() -> u8 { 1 } }",
        "pub type token = Size; pub struct Size; impl Size { pub fn size() -> u8 { 1 } }",
    ] {
        let entry = format!("#[cfg(test)] mod token {{}}\n#[cfg(not(test))] {open}\n");
        assert_eq!(
            outgoing(app, &[("src/parser/mod.rs", &entry)]),
            used,
            "{entry}"
        );
    }
}

#[test]
fn a_function_open_under_one_condition_and_closed_under_the_other_is_open() {
    let entry = "#[cfg(unix)] pub fn parse() -> u8 { 1 }\n#[cfg(not(unix))] fn parse() -> u8 { 2 }\n\
        #[cfg(not(windows))] pub fn load() -> u8 { 1 }\n#[cfg(windows)] fn load() -> u8 { 2 }\n";
    let app = "pub fn run() -> u8 { crate::parser::parse() + crate::parser::load() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    assert_eq!(outgoing(app, &[("src/parser/mod.rs", entry)]), used);
}
