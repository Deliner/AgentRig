use super::namesakes::{outgoing, outgoing_of};
use crate::structural_lint::tests::architecture::{disallowed::banned, rust};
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
fn a_function_of_a_foreign_block_under_a_condition_hides_no_open_one() {
    let app = "pub fn run() -> u8 { crate::parser::parse() }\n";
    let words = ("src/parser/words.rs", "pub fn parse() -> u8 { 1 }\n");
    let expected = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    for foreign in [
        "#[cfg(test)] extern \"C\" { fn parse() -> u8; }",
        "extern \"C\" { #[cfg(test)] fn parse() -> u8; }",
    ] {
        let entry = format!("mod words;\n{foreign}\npub use self::words::*;\n");
        let directory = [("src/parser/mod.rs", entry.as_str()), words];
        assert_eq!(outgoing(app, &directory), expected, "{entry}");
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
fn a_condition_on_an_item_of_a_closed_file_is_no_condition_of_the_file() {
    let library = "pub mod app; pub mod parser; pub mod words;\n";
    let given = "pub mod token { pub fn size() -> u8 { 1 } }\n";
    let entry = "mod lexer; mod token;\npub use self::lexer::*;\n\
        pub fn other() -> u8 { token::size() }\n";
    let app = "use crate::parser::*;\nuse crate::words::*;\n\
        pub fn run() -> u8 { token::size() + other() }\n";
    let words = [2, 3].map(|line| format!("src/app/mod.rs:{line} uses src/words/mod.rs"));
    let expected = json!({
        "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
        "src/words": words,
    });
    for item in ["#[cfg(test)] fn near() {}", "mod near { #![cfg(test)] }"] {
        let token = format!("{item}\npub fn size() -> u8 {{ 0 }}\n");
        let directories = [
            ("src/parser/mod.rs", entry),
            ("src/parser/lexer.rs", given),
            ("src/parser/token.rs", token.as_str()),
            ("src/words/mod.rs", given),
        ];
        let found = outgoing_of(library, app, &directories);
        assert_eq!(found, expected, "{item}");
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

#[test]
fn a_condition_may_end_with_a_comma_and_hold_a_comment() {
    for condition in [
        "any(\n    unix,\n    windows,\n)",
        "any(unix, windows),",
        "any(unix, /* the rest */ windows)",
        "any(\n    unix, // the first\n    all(windows, not(test,),),\n)",
    ] {
        let near = format!("#[cfg({condition})]\npub fn near() -> u8 {{ crate::parser::run() }}\n");
        let line = near.lines().count();
        let used = json!({"src/parser": [format!("src/app/mod.rs:{line} uses src/parser/mod.rs")]});
        let parser = [("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n")];
        assert_eq!(outgoing(&near, &parser), used, "{near}");
    }
}

const SLOW: &str = "#[cfg(not(feature = \"fast\"))]";
const FAST: &str = "#[cfg(feature = \"fast\")]";
const OPEN_NAMES: &str = "pub fn token() -> u8 { 1 }\npub mod token { pub fn run() -> u8 { 1 } }\n";
const CLOSED_NAMES: &str = "fn token() -> u8 { 2 }\nmod token { pub fn run() -> u8 { 2 } }\n";

fn counted_on_the_open_names(near: &str, file: (&str, &str)) {
    let app = "pub fn run() -> u8 { crate::parser::token() + \ncrate::parser::token::run() }\n";
    let used = json!({"src/parser": [
        "src/app/mod.rs:1 uses src/parser/mod.rs",
        "src/app/mod.rs:2 uses src/parser/lexer.rs",
    ]});
    let entry = format!("{near}\nmod lexer;\npub use lexer::*;\n");
    let directory = [
        ("src/parser/mod.rs", entry.as_str()),
        ("src/parser/lexer.rs", OPEN_NAMES),
        ("src/parser/reader.rs", OPEN_NAMES),
        ("src/parser/slow.rs", ""),
        ("src/parser/deep.rs", CLOSED_NAMES),
        file,
    ];
    let named = |(path, _): &(&str, &str)| match path.rsplit_once('/') {
        Some((_, "part.rs")) => entry.contains("part.rs"),
        Some((_, "reader.rs")) => entry.contains("mod reader"),
        Some((_, "deep.rs")) => entry.starts_with(FAST) && entry.contains("part.rs"),
        Some((_, "slow.rs")) => entry.contains("mod slow;"),
        _ => true,
    };
    let directory = Vec::from_iter(directory.into_iter().filter(named));
    assert_eq!(outgoing(app, &directory), used, "{entry}");
}

#[test]
fn a_condition_on_the_way_to_a_closed_name_is_a_condition_of_the_name() {
    let part = ("src/parser/part.rs", "include!(\"deep.rs\");\n");
    let taken = ("src/parser/part.rs", "use reader::*;\n");
    let included = format!("{FAST} include!(\"part.rs\");");
    let renamed = format!("{SLOW} mod slow;\n{SLOW} use slow as fast;");
    let inner = "mod fast { pub mod inner { pub fn token() -> u8 { 2 } } }";
    let renamed_inner =
        format!("{SLOW} mod slow {{ pub mod inner {{}} }}\n{SLOW} use slow as fast;");
    for (near, file) in [
        (format!("mod reader;\n{included}"), taken),
        (included, part),
        (
            format!("{FAST} mod fast;\n{renamed}\nuse fast::*;"),
            ("src/parser/fast.rs", OPEN_NAMES),
        ),
        (
            format!("{FAST} {inner}\n{renamed_inner}\nuse fast::inner::*;"),
            part,
        ),
    ] {
        counted_on_the_open_names(&near, file);
    }
}

#[test]
fn a_condition_on_the_module_that_holds_both_names_is_no_condition_between_them() {
    let library = "#[cfg(unix)]\npub mod parser;\n#[cfg(unix)]\npub mod app;\n";
    let app = "pub fn run() -> u8 { crate::parser::facade::token::run() }\n";
    let token = |size: u8| format!("pub mod token {{ pub fn run() -> u8 {{ {size} }} }}\n");
    let [lexer, reader, third] = [1, 2, 3].map(token);
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/third.rs"]});
    for around in ["super", "crate::parser"] {
        let facade = format!("pub use {around}::words::*;\npub use {around}::third::*;\n");
        let words = format!("use {around}::reader::*;\npub use {around}::lexer::*;\n");
        let directories = [
            (
                "src/parser/mod.rs",
                "pub mod facade;\nmod words;\nmod lexer;\nmod reader;\nmod third;\n",
            ),
            ("src/parser/facade.rs", facade.as_str()),
            ("src/parser/words.rs", words.as_str()),
            ("src/parser/lexer.rs", lexer.as_str()),
            ("src/parser/reader.rs", reader.as_str()),
            ("src/parser/third.rs", third.as_str()),
        ];
        assert_eq!(outgoing_of(library, app, &directories), used, "{around}");
    }
}

#[test]
fn an_import_of_a_conditional_include_is_told_from_the_type_of_the_other_branch() {
    let created = "std::fs::File::create";
    for (include, item, expected) in [
        (
            "#[cfg(windows)]",
            "#[cfg(not(windows))]",
            vec![format!("4 {created}")],
        ),
        ("#[cfg(windows)]", "", Vec::new()),
    ] {
        let consumer = rust(&format!(
            "{include} include!(\"part.rs\");\n{item} pub struct Own;\n\
             {item} impl Own {{ pub fn create(_: &str) {{}} }}\n\
             pub fn run() {{ let _ = Own::create(\"a\"); }}\n"
        ));
        consumer.write("src/a/part.rs", "use std::fs::File as Own;\n");
        consumer.contract("src/a");
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(banned(&consumer, &[created]), expected, "{item}");
    }
}

const ENTRY: &str = "pub mod far;\npub mod near;\npub mod own;\npub mod made;\n";
const RUNS: &str =
    "pub mod tools { pub fn run() -> u8 { 1 } }\npub fn one() -> u8 { 1 }\npub struct Vec;\n";
const OWN: &str =
    "#[cfg(unix)] pub mod tools { pub fn run() -> u8 { 2 } }\npub fn run() -> u8 { 3 }\n";
const MADE: &str = "macro_rules! made { () => { pub fn two() -> u8 { 2 } } }\nmade!();\n";
const BEHIND_A_CONDITIONAL_NAME: [(&str, &[&str]); 15] = [
    (
        "use crate::parser::near::tools;\npub fn run() -> u8 {\n\
         #[cfg(unix)] use crate::parser::far::tools;\n\
         { #[cfg(unix)] use crate::parser::own::tools;\ntools::run() } }",
        &["near", "own"],
    ),
    (
        "pub fn run() -> u8 {\n#[cfg(unix)] use crate::parser::near as sys;\n\
         #[cfg(windows)] use crate::parser::far as sys;\nsys::one() }",
        &["far", "near"],
    ),
    (
        "use crate::parser::far as sys;\npub fn run() -> u8 {\n\
         #[cfg(unix)] use crate::parser::near as sys;\nsys::one() }",
        &["far", "near"],
    ),
    (
        "use std::fmt::*;\nuse std::ptr::*;\npub fn run(_: Option<Error>) -> u8 {\n\
         #[cfg(not(windows))] use crate::parser::near::tools;\ntools::run() }",
        &["near"],
    ),
    (
        "use crate::parser::near::tools as sys;\npub fn run() -> u8 {\n\
         #[cfg(unix)] use crate::parser::far::tools as sys;\nsys::run() }",
        &["far", "near"],
    ),
    (
        "use crate::parser::near::tools as sys;\npub fn run() -> u8 {\n\
         #[cfg(windows)] use crate::parser::far::tools as sys;\nsys::run() }",
        &["far", "near"],
    ),
    (
        "use crate::parser::near::tools as sys;\npub fn other() -> u8 { sys::run() }\n\
         pub fn run() -> u8 { #[cfg(unix)] use crate::parser::far::tools as sys;\n\
         #[cfg(not(unix))] use crate::parser::own as sys;\nsys::run() }",
        &["far", "own"],
    ),
    (
        "use crate::parser::near::tools;\npub fn run() -> u8 {\n\
         use crate::parser::own::*;\ntools::run() }",
        &["near", "own"],
    ),
    (
        "use crate::parser::near::tools;\npub fn run() -> u8 {\n\
         #[cfg(unix)] use crate::parser::far::*;\ntools::run() }",
        &["far", "near"],
    ),
    (
        "use crate::parser::near as sys;\npub fn run() -> u8 {\n\
         #[cfg(windows)] struct sys;\nsys::one() }",
        &["near"],
    ),
    (
        "pub use crate::parser::made::*;\npub fn run() -> u8 {\n\
         #[cfg(unix)] use crate::parser::near::tools as sys;\nsys::run() }",
        &["near"],
    ),
    (
        "pub use crate::parser::made::*;\npub mod inner { use super::*;\npub fn run() -> u8 {\n\
         #[cfg(unix)] use crate::parser::near::tools as sys;\nsys::run() + two() } }",
        &["near"],
    ),
    (
        "pub use crate::parser::made::*;\n#[cfg(windows)] use crate::parser::near::Vec;\n\
         pub fn run() -> usize { let all: std::vec::Vec<u8> = Vec::new(); all.len() }",
        &["near"],
    ),
    (
        "use crate::parser::near::tools;\npub fn run() -> u8 {\n\
         #[cfg(unix)] use crate::parser::own::*;\n\
         #[cfg(not(unix))] use crate::parser::far::*;\ntools::run() }",
        &["far", "own"],
    ),
    (
        "pub fn run() -> u8 {\nuse crate::parser::near::*;\n#[cfg(windows)] struct tools;\n\
         #[cfg(windows)] impl tools { fn run() -> u8 { 1 } }\n#[cfg(not(windows))] return 1;\n\
         #[cfg(windows)] return tools::run(); }",
        &[],
    ),
];

#[test]
fn a_name_of_the_file_stays_possible_behind_a_conditional_one_of_a_block() {
    let files = [("far", RUNS), ("near", RUNS), ("own", OWN), ("made", MADE)];
    let files = files.map(|(name, text)| (format!("src/parser/{name}.rs"), text));
    let files = files.iter().map(|(path, text)| (path.as_str(), *text));
    let directory = Vec::from_iter([("src/parser/mod.rs", ENTRY)].into_iter().chain(files));
    for (app, expected) in BEHIND_A_CONDITIONAL_NAME {
        let calling = format!("src/app/mod.rs:{} uses ", app.lines().count());
        let used = outgoing(&format!("{app}\n"), &directory);
        let used = used["src/parser"].as_array().unwrap().iter();
        let used = used.filter_map(|edge| edge.as_str()?.strip_prefix(&calling));
        let expected = expected.iter().map(|name| format!("src/parser/{name}.rs"));
        assert_eq!(Vec::from_iter(used), Vec::from_iter(expected), "{app}");
    }
}

const ASKED_IN_ONE_BUILD: [(&str, &[usize]); 10] = [
    (
        "#[cfg(not(unix))] use self::own::process;\nuse std::*;\n\
         #[cfg(unix)] pub fn run() -> u32 { process::id() }",
        &[3],
    ),
    (
        "#[cfg(not(unix))] use std::process;\nuse self::own::*;\n\
         #[cfg(unix)] pub fn run() -> u32 { process::id() }",
        &[],
    ),
    (
        "#[cfg(not(unix))] use std::*;\n#[cfg(unix)] use self::own::*;\n\
         #[cfg(unix)] pub fn run() -> u32 { process::id() }",
        &[],
    ),
    (
        "#[cfg(unix)] pub mod low {\n#[cfg(not(unix))] use std::*;\nuse super::own::*;\n\
         pub fn run() -> u32 { process::id() } }",
        &[],
    ),
    (
        "#[cfg(unix)] #[inline] pub fn run() -> u32 {\n#[cfg(not(unix))] use std::process;\n\
         use self::own::process;\nprocess::id() }",
        &[],
    ),
    (
        "#[cfg(unix)] pub fn run() -> u32 {\n#[cfg(not(unix))] use self::own::process;\n\
         use std::process;\nprocess::id() }",
        &[4],
    ),
    (
        "pub fn run() -> u32 {\n#[cfg(not(unix))] use std::*;\n#[cfg(unix)] use self::own::*;\n\
         match 1 { #[cfg(unix)] _ => process::id(), #[cfg(not(unix))] _ => 0 } }",
        &[],
    ),
    (
        "use self::own::process;\n#[cfg(unix)] pub fn run() -> u32 {\n\
         #[cfg(not(unix))] use std::*;\nprocess::id() }",
        &[],
    ),
    (
        "#[cfg(unix)] pub fn run() -> u32 {\n#[cfg(not(unix))] use std::process::*;\n\
         use self::own::process::*;\nid() }",
        &[],
    ),
    (
        "#[cfg(unix)] pub fn run() -> u32 {\n#[cfg(not(unix))] use std::process::id;\n\
         use self::own::process::id;\nid() }",
        &[],
    ),
];

#[test]
fn a_name_asked_in_one_build_does_not_see_the_lines_of_the_other() {
    let own = "pub mod own { pub mod process { pub fn id() -> u32 { 1 } } }";
    for (source, lines) in ASKED_IN_ONE_BUILD {
        let consumer = rust(&format!("{source}\n{own}\n"));
        consumer.contract("src/a");
        consumer.compiles("src/lib.rs", &[]);
        let expected = lines.iter().map(|line| format!("{line} std::process::id"));
        let expected = Vec::from_iter(expected);
        assert_eq!(
            banned(&consumer, &["std::process::id"]),
            expected,
            "{source}"
        );
    }
}
