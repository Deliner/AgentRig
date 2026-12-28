use super::namesakes::{outgoing, outgoing_of};
use crate::structural_lint::tests::architecture::rust;
use serde_json::json;

const BASE: (&str, &str) = (
    "src/base/mod.rs",
    "pub mod tools { pub fn run() -> u8 { 1 } }\n",
);
const WORDS: (&str, &str) = (
    "src/words/mod.rs",
    "pub mod tools { pub fn run() -> u8 { 2 } }\n",
);

#[test]
fn a_file_uses_the_module_that_its_wildcards_bring_first() {
    let child = (
        "src/app/inner.rs",
        "use super::*;\npub use crate::words::*;\n",
    );
    let ways = ["use crate::base::*;\n", "pub use self::inner::*;\n"];
    let backward = ways.iter().rev().copied();
    for (wildcards, line) in [(ways.concat(), 1), (String::from_iter(backward), 2)] {
        let app = format!("{wildcards}mod inner;\npub fn run() -> u8 {{ tools::run() }}\n");
        let used = json!({
            "src/base": [
                format!("src/app/mod.rs:{line} uses src/base/mod.rs"),
                "src/app/mod.rs:4 uses src/base/mod.rs",
            ],
            "src/words": ["src/app/inner.rs:2 uses src/words/mod.rs"],
        });
        let library = "pub mod app; pub mod base; pub mod words;\n";
        assert_eq!(
            outgoing_of(library, &app, &[BASE, WORDS, child]),
            used,
            "{app}"
        );
    }
}

#[test]
fn a_disputed_name_is_no_witness_of_itself() {
    let store = (
        "src/store/mod.rs",
        "use crate::base::*;\npub use crate::words::*;\n",
    );
    let second = (
        "src/second/mod.rs",
        "pub use crate::store::*;\npub use crate::third::*;\n",
    );
    let third = ("src/third/mod.rs", "pub use crate::store::*;\n");
    let library = "pub mod app; pub mod base; pub mod parser; pub mod second; pub mod store; \
         pub mod third; pub mod words;\n";
    let app = "use crate::parser::*;\nuse crate::base::*;\npub fn run() -> u8 { tools::run() }\n";
    for parser in [
        "pub use crate::store::*;\npub use crate::second::*;\n",
        "pub mod lexer { pub use super::*; }\npub use self::lexer::*;\npub use crate::store::*;\n",
    ] {
        let entry = ("src/parser/mod.rs", parser);
        let used = json!({
            "src/base": ["src/app/mod.rs:2 uses src/base/mod.rs", "src/app/mod.rs:3 uses src/base/mod.rs"],
            "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
        });
        let directories = [BASE, WORDS, store, second, third, entry];
        assert_eq!(outgoing_of(library, app, &directories), used, "{parser}");
    }
}

#[test]
fn a_file_that_brings_the_name_first_is_no_rival_of_it() {
    let parent = "pub mod inner { pub use crate::base::*; use super::*; }\n\
         use crate::base::*;\npub use crate::words::*;\n";
    let library = "pub mod app; pub mod base; pub mod parser; pub mod words;\n";
    let app = "pub fn run() -> u8 { crate::parser::inner::tools::run() }\n";
    let used = json!({"src/base": ["src/app/mod.rs:1 uses src/base/mod.rs"]});
    let directories = [BASE, WORDS, ("src/parser/mod.rs", parent)];
    assert_eq!(outgoing_of(library, app, &directories), used);
}

#[test]
fn a_disputed_name_is_found_among_files_that_all_bring_each_other() {
    let count = 12;
    let parser = String::from_iter((0..count).map(|own| {
        let others = (0..count).filter(|other| *other != own).map(|other| {
            let access = ["", "pub "][(own + other) % 2];
            format!("{access}use super::m{other}::*; ")
        });
        let others = String::from_iter(others);
        format!("pub mod m{own} {{ use crate::base::*; pub use crate::words::*; {others}}}\n")
    }));
    let library = "pub mod app; pub mod base; pub mod parser; pub mod words;\n";
    let app =
        "use crate::parser::m0::*;\nuse crate::base::*;\npub fn run() -> u8 { tools::run() }\n";
    let used = json!({
        "src/base": ["src/app/mod.rs:2 uses src/base/mod.rs", "src/app/mod.rs:3 uses src/base/mod.rs"],
        "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
    });
    let directories = [BASE, WORDS, ("src/parser/mod.rs", parser.as_str())];
    assert_eq!(outgoing_of(library, app, &directories), used);
}

#[test]
fn a_name_brought_under_another_name_is_a_rival_too() {
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod facade; mod gears; mod lexer; mod reader; mod words;\n",
        ),
        (
            "src/parser/facade.rs",
            "pub use super::words::*;\npub use super::reader::*;\n",
        ),
        (
            "src/parser/gears.rs",
            "pub mod gears { pub fn run() -> u8 { 3 } }\n",
        ),
        (
            "src/parser/lexer.rs",
            "pub mod parse { pub fn run() -> u8 { 2 } }\n",
        ),
        (
            "src/parser/reader.rs",
            "pub use super::gears::gears as parse;\n",
        ),
        (
            "src/parser/words.rs",
            "use super::reader::*;\npub use super::lexer::*;\n",
        ),
    ];
    let app = "pub fn run() -> u8 { crate::parser::facade::parse::run() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/gears.rs"]});
    assert_eq!(outgoing(app, &directory), used);
}

#[test]
fn a_file_that_gets_the_name_back_sooner_than_another_is_no_rival_of_it() {
    let parser = "pub mod head { use super::round::*; pub use crate::words::tools as text; pub use super::tail::*; }\n\
        pub mod tail { pub use super::head::*; pub use crate::base::tools as token; }\n\
        mod names { pub use super::tail::text as token; }\n\
        mod round { pub use super::names::*; pub(crate) use super::head::*; }\n";
    let library = "pub mod app; pub mod base; pub mod parser; pub mod words;\n";
    let directories = [BASE, WORDS, ("src/parser/mod.rs", parser)];
    let first = json!({"src/base": ["src/app/mod.rs:1 uses src/base/mod.rs"]});
    let second = json!({
        "src/base": ["src/app/mod.rs:2 uses src/base/mod.rs"],
        "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
    });
    for (app, used) in [
        (
            "pub fn run() -> u8 { crate::parser::head::token::run() }\n",
            first,
        ),
        (
            "use crate::parser::head::*;\npub fn run() -> u8 { token::run() }\n",
            second,
        ),
    ] {
        assert_eq!(outgoing_of(library, app, &directories), used, "{app}");
    }
}

#[test]
fn a_disputed_module_brings_nothing_to_an_import_by_name() {
    let directories = [
        (
            "src/facade/mod.rs",
            "pub use crate::words::*;\npub use crate::parser::parse as token;\n",
        ),
        ("src/words/mod.rs", "pub enum token { One }\n"),
        (
            "src/parser/mod.rs",
            "pub fn parse() {}\nuse crate::lexer::*;\npub(crate) use crate::base::*;\n",
        ),
        ("src/lexer/mod.rs", "pub(crate) struct parse;\n"),
        ("src/base/mod.rs", "pub mod parse {}\n"),
    ];
    let library = "pub mod app; pub mod base; pub mod facade; pub mod lexer; pub mod parser; pub mod words;\n";
    let app = "pub fn run() -> crate::facade::token { crate::facade::token::One }\n";
    let used = json!({"src/facade": ["src/app/mod.rs:1 uses src/facade/mod.rs"]});
    assert_eq!(outgoing_of(library, app, &directories), used);
}

#[test]
fn a_disputed_name_that_no_other_way_confirms_stays_unknown() {
    let consumer = rust(
        "pub mod parser { pub mod words { pub use super::lexer::*; use super::reader::*; }\n\
         mod lexer { pub mod token { pub fn run() -> u8 { 1 } } }\n\
         mod reader { pub mod token { pub fn run() -> u8 { 2 } } } }\n\
         pub fn run() -> u8 { self::parser::words::token::run() }",
    );
    consumer.rejects("unresolved Rust name");
}

#[test]
fn a_disputed_name_is_judged_anew_for_each_file_that_asks_for_it() {
    let files = [
        (
            "src/parser/mod.rs",
            "pub mod facade; mod agreed; mod plain; mod words; mod lexer; mod reader;\n",
        ),
        ("src/parser/plain.rs", "pub use super::words::*;\n"),
        (
            "src/parser/agreed.rs",
            "pub use super::words::*;\nuse super::lexer::*;\n",
        ),
        (
            "src/parser/words.rs",
            "pub use super::lexer::*;\nuse super::reader::*;\n",
        ),
        (
            "src/parser/lexer.rs",
            "pub mod token { pub fn run() -> u8 { 1 } }\n",
        ),
        (
            "src/parser/reader.rs",
            "pub mod token { pub fn run() -> u8 { 2 } }\n",
        ),
    ];
    let app = "pub fn run() -> u8 { crate::parser::facade::token::run() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/lexer.rs"]});
    for facade in [
        "pub use super::plain::*;\npub use super::agreed::*;\n",
        "pub use super::agreed::*;\npub use super::plain::*;\n",
    ] {
        let directory = [&files[..], &[("src/parser/facade.rs", facade)]].concat();
        assert_eq!(outgoing(app, &directory), used, "{facade}");
    }
}

#[test]
fn a_function_is_known_beside_a_closed_wildcard_that_brings_a_crate_module_of_its_name() {
    let library = "pub mod app; pub mod base; pub mod parser; pub mod words;\n";
    let app = "pub fn run() -> u8 { crate::parser::time() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    let lines = ["pub use crate::base::*;\n", "use crate::words::*;\n"];
    for parser in [lines.concat(), [lines[1], lines[0]].concat()] {
        let directories = [
            ("src/base/mod.rs", "pub fn time() -> u8 { 1 }\n"),
            ("src/words/mod.rs", "pub use std::time;\n"),
            ("src/parser/mod.rs", &parser),
        ];
        assert_eq!(outgoing_of(library, app, &directories), used, "{parser}");
    }
}
