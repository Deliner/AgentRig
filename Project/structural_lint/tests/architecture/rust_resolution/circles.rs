use super::crates::peer;
use super::namesakes::{outgoing, outgoing_of, used_outside};
use crate::structural_lint::tests::architecture::disallowed_crates::{
    beside_two_crates, compile_with_two_crates,
};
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
fn an_import_does_not_wait_for_a_closed_one_that_takes_the_name_back_from_it() {
    let directory = [
        ("src/parser/mod.rs", "pub mod facade; mod words;\n"),
        (
            "src/parser/facade.rs",
            "pub use super::words::*;\nuse crate::app::parse::{self};\n\
             pub fn parse() -> u8 { parse::run() }\n",
        ),
        ("src/parser/words.rs", MODULE),
    ];
    let app = "pub use crate::parser::facade::parse;\npub fn run() -> u8 { parse::run() }\n";
    let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses src/parser/words.rs"));
    assert_eq!(outgoing(app, &directory), json!({ "src/parser": used }));
}

const TYPE: &str = "pub enum parse {} impl parse { pub fn run() -> u8 { 3 } }\n";
const MODULE: &str = "pub mod parse { pub fn run() -> u8 { 2 } }\n";
const DISPUTED: &[(&str, &str)] = &[
    (
        "src/tail/mod.rs",
        "pub use crate::parser::reader as source;\n",
    ),
    (
        "src/head/mod.rs",
        "pub use crate::parser::lexer as other;\n",
    ),
    (
        "src/parser/mod.rs",
        "pub mod facade; pub mod lexer; pub mod reader; mod words;\n",
    ),
    (
        "src/parser/facade.rs",
        "pub use super::words::*;\npub use super::reader::*;\n",
    ),
    ("src/parser/lexer.rs", MODULE),
    ("src/parser/reader.rs", TYPE),
    (
        "src/parser/words.rs",
        "use crate::tail::source::*;\npub use crate::head::other::*;\n",
    ),
];
const TAKEN_TWICE: &[(&str, &str)] = &[
    (
        "src/tail/mod.rs",
        "pub use crate::parser::reader as source;\n",
    ),
    (
        "src/head/mod.rs",
        "pub use crate::parser::lexer as other;\n",
    ),
    (
        "src/parser/mod.rs",
        "pub mod facade; pub mod lexer; pub mod reader; mod words;\n\
         use crate::head::other::*;\npub use crate::tail::source::*;\n",
    ),
    (
        "src/parser/facade.rs",
        "pub use super::words::parse::{self};\n",
    ),
    ("src/parser/lexer.rs", MODULE),
    ("src/parser/reader.rs", "pub use super::lexer::*;\n"),
    ("src/parser/words.rs", "pub use super::parse::{self};\n"),
];
const BOTH_KINDS: &[(&str, &str)] = &[
    ("src/tail/mod.rs", "pub fn last() -> u8 { 1 }\n"),
    (
        "src/head/mod.rs",
        "pub use crate::parser::lexer as other;\n",
    ),
    (
        "src/parser/mod.rs",
        "pub mod lexer;\n\
         use self::lexer::*;\npub use crate::head::other::*;\npub mod facade;\n",
    ),
    ("src/parser/facade.rs", "pub use super::parse;\n"),
    (
        "src/parser/lexer.rs",
        "pub mod parse { pub fn run() -> u8 { 2 } }\npub fn parse() -> u8 { 1 }\n",
    ),
];
const ORDERS: [[&str; 3]; 6] = [
    ["tail", "parser", "head"],
    ["tail", "head", "parser"],
    ["parser", "tail", "head"],
    ["parser", "head", "tail"],
    ["head", "tail", "parser"],
    ["head", "parser", "tail"],
];

#[test]
fn wildcards_that_wait_for_other_files_mean_the_same_in_any_order_of_the_modules() {
    let app = "use crate::parser::facade::parse;\npub fn run() -> u8 { parse::run() }\n";
    for (directories, called) in [
        (DISPUTED, "facade"),
        (TAKEN_TWICE, "lexer"),
        (BOTH_KINDS, "lexer"),
    ] {
        let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses src/parser/{called}.rs"));
        let used = json!({ "src/parser": used });
        for order in ORDERS {
            let [first, second, third] = order;
            let library =
                format!("pub mod {first}; pub mod {second}; pub mod {third}; pub mod app;\n");
            let found = outgoing_of(&library, app, directories);
            assert_eq!(found, used, "{called} {order:?}");
        }
    }
}

#[test]
fn a_circle_behind_two_wildcards_means_the_same_in_any_order_of_the_wildcards() {
    let open = "pub use self::words::*;";
    for narrower in ["use self::facade::*;", "pub(super) use self::facade::*;"] {
        for wildcards in [[narrower, open], [open, narrower]] {
            let consumer = rust(&format!(
                "pub mod parser {{ {} pub use self::opener::read; \
                 mod facade {{ pub use super::words::*; pub use super::lexer::*; }} \
                 mod words {{ pub use super::facade::*; }} \
                 mod lexer {{ pub fn parse() -> u8 {{ 1 }} }} \
                 mod opener {{ pub use super::parse as read; }} }} \
                 pub fn run() -> u8 {{ self::parser::read() }}",
                wildcards.concat()
            ));
            consumer.compiles("src/lib.rs", &[]);
            consumer.passes();
        }
    }
}

#[test]
fn a_function_taken_back_by_a_closed_wildcard_is_no_cycle() {
    let consumer = rust(
        "pub mod parser { pub use self::words::parse; \
         pub mod facade { pub use super::lexer::*; use super::words::*; \
         pub fn other() -> u8 { helped() } } \
         mod lexer { pub fn parse() -> u8 { 1 } } \
         mod reader { pub use super::facade::parse; } \
         mod words { pub use super::reader::parse; pub fn helped() -> u8 { 1 } } } \
         pub fn run() -> u8 { self::parser::parse() }",
    );
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
}

#[test]
fn a_function_that_comes_back_through_its_entry_is_as_open_as_its_open_way() {
    let ways = ["pub use super::*;\n", "pub use super::lexer::*;\n"];
    let backward = ways.iter().rev().copied();
    for inner in [ways.concat(), String::from_iter(backward)] {
        let directory = [
            (
                "src/parser/mod.rs",
                "mod inner; mod lexer;\nuse lexer::*;\npub use inner::parse as read;\n\
                 pub fn other() -> u8 { parse() }\n",
            ),
            ("src/parser/inner.rs", inner.as_str()),
            ("src/parser/lexer.rs", "pub fn parse() -> u8 { 1 }\n"),
        ];
        let app = "pub fn run() -> u8 { crate::parser::read() }\n";
        let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
        assert_eq!(outgoing(app, &directory), used, "{inner}");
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

#[test]
fn an_import_named_as_the_module_it_goes_through_is_no_cycle() {
    let parser = "pub mod tools { pub mod inner { pub fn run() -> u8 { 1 } } }\n";
    let app =
        "use crate::parser::*;\nuse tools::inner as tools;\npub fn run() -> u8 { tools::run() }\n";
    let used = [1, 2, 3].map(|line| format!("src/app/mod.rs:{line} uses src/parser/mod.rs"));
    let found = outgoing(app, &[("src/parser/mod.rs", parser)]);
    assert_eq!(found, json!({ "src/parser": used }));
}

#[test]
fn a_line_passed_again_by_another_way_to_the_name_is_no_circle() {
    let lexer = "pub mod words {\n    pub use self::types::Kind;\n    pub mod types {\n        \
                 pub use crate::parser::words::low::Kind;\n    }\n    mod low {\n        \
                 pub struct Kind(pub u8);\n    }\n}\n";
    let app = "pub fn run(kind: crate::parser::words::Kind) -> u8 { kind.0 }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/lexer.rs"]});
    for opened in ["pub use lexer::words;", "pub use lexer::*;"] {
        let entry = format!("mod lexer;\n{opened}\n");
        let directory = [
            ("src/parser/mod.rs", entry.as_str()),
            ("src/parser/lexer.rs", lexer),
        ];
        assert_eq!(outgoing(app, &directory), used, "{opened}");
    }
}

#[test]
fn a_name_is_sought_once_among_files_that_all_bring_each_other() {
    let count = 14;
    for (outside, called) in [("", "String::new()"), ("pub use std::env::*;", "args()")] {
        let modules = String::from_iter((0..count).map(|own| {
            let others = (0..count).filter(|other| *other != own);
            let others = others.map(|other| format!("pub use super::m{other}::*; "));
            let others = String::from_iter(others);
            format!("pub mod m{own} {{ {others}{outside} pub fn made{own}() {{ {called}; }} }}\n")
        }));
        let consumer = rust(&modules);
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
    }
}

#[test]
fn lines_that_give_one_name_and_begin_with_it_are_each_followed_past_the_others() {
    let parts = 0..12;
    let modules = parts.clone().map(|part| format!("pub mod x{part} {{}}\n"));
    let parser = String::from_iter(modules) + "pub fn go() {}\n";
    let lines = parts.map(|part| format!("#[cfg(x{part})] use pick::x{part} as pick;\n"));
    let lines = String::from_iter(lines);
    let app = format!("use crate::parser as pick;\npub fn run() {{\n{lines}pick::go() }}\n");
    let used = [1].into_iter().chain(3..=15);
    let used = used.map(|line| format!("src/app/mod.rs:{line} uses src/parser/mod.rs"));
    let expected = json!({"src/parser": Vec::from_iter(used)});
    let found = outgoing(&app, &[("src/parser/mod.rs", parser.as_str())]);
    assert_eq!(found, expected);
}

#[test]
fn a_long_chain_of_wildcards_is_followed_to_its_end() {
    let length = 100;
    let links =
        (1..length).map(|link| format!("pub mod m{link} {{ pub use super::m{}::*; }}\n", link + 1));
    let links = String::from_iter(links);
    let parser = format!("{links}pub mod m{length} {{ pub fn parse() -> u8 {{ 1 }} }}\n");
    let app = "pub fn run() -> u8 { crate::parser::m1::parse() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    let directory = [("src/parser/mod.rs", parser.as_str())];
    assert_eq!(outgoing(app, &directory), used);
}

#[test]
fn a_chain_of_wildcards_that_the_analysis_cannot_follow_is_told() {
    let links = (0..130).map(|link| {
        let next = link + 1;
        format!("pub mod m{link} {{ pub use super::m{next}::*; }}\n")
    });
    let source = String::from_iter(links) + "pub mod m130 { pub fn run() {} }\n";
    rust(&source).rejects("infinite recursion in glob imports");
}

#[test]
fn an_open_name_does_not_wait_for_a_closed_import_beside_it() {
    let wildcards = "pub use super::words::*;\npub use super::lexer::*;\n";
    let made = "use std::fmt::*;\nthread_local! { static SIZE: u8 = 1; }\n";
    let app = "pub fn run() { let _ = crate::parser::Token::get(); }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    for facade in [wildcards.to_owned(), format!("{made}{wildcards}")] {
        let files = [
            (
                "src/parser/mod.rs",
                "mod facade;\nmod lexer;\nmod words;\npub use self::facade::Token;\n",
            ),
            ("src/parser/facade.rs", facade.as_str()),
            (
                "src/parser/words.rs",
                "use crate::parser::Token;\npub fn made() -> Token { Token::get() }\n",
            ),
            (
                "src/parser/lexer.rs",
                "pub struct Token;\nimpl Token { pub fn get() -> Self { Self } }\n",
            ),
        ];
        assert_eq!(outgoing(app, &files), used, "{facade}");
    }
}

const NAMED_AS_ITS_CRATE: [(&str, &[&str]); 5] = [
    (
        "pub fn run() -> u8 {\nuse peer::peer;\nuse peer::*;\npeer::go() }\n",
        &[
            "2 uses src/b/peer.rs",
            "3 uses src/b/peer.rs",
            "4 uses src/b/peer.rs",
        ],
    ),
    (
        "use ::peer::peer;\npub fn run() -> u8 {\nuse peer::deep;\ndeep::go() }\n",
        &[
            "1 uses src/b/peer.rs",
            "3 uses src/b/peer.rs",
            "4 uses src/b/peer.rs",
        ],
    ),
    (
        "use ::peer::peer;\nuse peer::deep;\npub fn run() -> u8 {\ndeep::go() }\n",
        &[
            "1 uses src/b/peer.rs",
            "2 uses src/b/peer.rs",
            "4 uses src/b/peer.rs",
        ],
    ),
    (
        "use ::peer::peer;\npub fn run() -> u8 {\nuse peer as sys;\nsys::deep::go() }\n",
        &[
            "1 uses src/b/peer.rs",
            "3 uses src/b/peer.rs",
            "4 uses src/b/peer.rs",
        ],
    ),
    (
        "pub mod own { pub mod peer { pub fn go() -> u8 { 3 } } }\npub fn run() -> u8 {\n\
         use self::own::peer; {\nuse peer::*;\npeer::go() } }\npub fn far() -> u8 { ::peer::deep::go() }\n",
        &["6 uses src/b/deep.rs"],
    ),
];

#[test]
fn a_module_named_as_its_crate_is_entered_by_the_lines_that_start_from_it() {
    for (source, uses) in NAMED_AS_ITS_CRATE {
        let consumer = peer(source);
        consumer.external("rust: [std, peer]");
        consumer.target("pub mod deep;\npub mod peer;\n");
        consumer.write("src/b/deep.rs", "pub fn go() -> u8 { 1 }\n");
        let text = "pub mod deep { pub fn go() -> u8 { 2 } }\npub fn go() -> u8 { 4 }\n";
        consumer.write("src/b/peer.rs", text);
        consumer.contract("src/b");
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        let used = Vec::from_iter(uses.iter().map(|used| format!("src/a/mod.rs:{used}")));
        let found = used_outside(&consumer, "src/a");
        assert_eq!(found, json!({ "src/b": used }), "{source}");
    }
}

#[test]
fn a_module_of_a_crate_hides_the_crate_of_its_name() {
    for opened in ["::peer::far", "self::near::far"] {
        let source = format!(
            "pub mod near {{ pub use peer::far; }}\npub fn run() -> u8 {{\nuse {opened}; {{\n\
             use far::*;\nfar::go() }} }}\n"
        );
        let [near, own] =
            [1, 2].map(|value| format!("pub mod far {{ pub fn go() -> u8 {{ {value} }} }}\n"));
        let consumer = beside_two_crates(&source, &near, &own);
        consumer.external("rust: [std, peer, far]");
        compile_with_two_crates(&consumer);
        let used = [1, 3, 4, 5].map(|line| format!("src/a/mod.rs:{line} uses src/b/mod.rs"));
        let found = used_outside(&consumer, "src/a");
        assert_eq!(found, json!({ "src/b": used }), "{opened}");
    }
}

#[test]
fn a_wildcard_may_start_from_a_module_that_a_wildcard_of_a_crate_brings() {
    let source = "use peer::*;\nuse deep::*;\npub fn run() -> u8 { go() + deep::go() }\n";
    let consumer = peer(source);
    consumer.external("rust: [std, peer]");
    consumer.target("pub mod deep;\n");
    consumer.write("src/b/deep.rs", "pub fn go() -> u8 { 1 }\n");
    consumer.contract("src/b");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    let used = [
        "1 uses src/b/mod.rs",
        "2 uses src/b/deep.rs",
        "3 uses src/b/deep.rs",
    ];
    let used = used.map(|used| format!("src/a/mod.rs:{used}"));
    assert_eq!(used_outside(&consumer, "src/a"), json!({ "src/b": used }));
}

#[test]
fn a_facade_and_a_wildcard_of_opposite_builds_hide_the_crate_of_their_name() {
    let source = "#[cfg(not(unix))] use peer::*;\npub mod near { #[cfg(unix)] pub use peer::*; }\n\
                  pub fn run() -> u8 {\nuse self::near::*;\nfar::go() }\n";
    let [near, own] =
        [1, 2].map(|value| format!("pub mod far {{ pub fn go() -> u8 {{ {value} }} }}\n"));
    let consumer = beside_two_crates(source, &near, &own);
    consumer.external("rust: [std, peer, far]");
    compile_with_two_crates(&consumer);
    let used = [1, 2, 5].map(|line| format!("src/a/mod.rs:{line} uses src/b/mod.rs"));
    assert_eq!(used_outside(&consumer, "src/a"), json!({ "src/b": used }));
}
