use super::namesakes::{outgoing, outgoing_of};
use crate::structural_lint::tests::architecture::{declared, rust};
use serde_json::json;

const BASE: (&str, &str) = (
    "src/base/mod.rs",
    "pub mod tools { pub fn run() -> u8 { 1 } }\n",
);
const WORDS: (&str, &str) = (
    "src/words/mod.rs",
    "pub mod tools { pub fn run() -> u8 { 2 } }\n",
);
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
fn a_disputed_name_is_found_behind_two_modules_that_open_each_other_for_themselves() {
    let library = "pub mod app; pub mod base; pub mod parser; pub mod words;\n";
    let parser = "pub mod head { pub use crate::base::*; use super::tail::*; }\n\
        pub mod tail { pub use crate::base::*; use super::head::*; }\n";
    let app = "pub fn run() -> u8 { crate::parser::head::tools::run() }\n";
    let used = json!({"src/base": ["src/app/mod.rs:1 uses src/base/mod.rs"]});
    let directories = [BASE, WORDS, ("src/parser/mod.rs", parser)];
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
        ("src/parser/lexer.rs", MODULE),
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
fn a_name_that_no_file_has_is_sought_once_among_files_that_all_bring_each_other() {
    let count = 14;
    let modules = String::from_iter((0..count).map(|own| {
        let others = (0..count).filter(|other| *other != own);
        let others = others.map(|other| format!("pub use super::m{other}::*; "));
        let others = String::from_iter(others);
        format!("pub mod m{own} {{ {others}pub fn made{own}() -> String {{ String::new() }} }}\n")
    }));
    let consumer = rust(&modules);
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
}

#[test]
fn a_long_chain_of_wildcards_is_followed_to_its_end() {
    let length = 1000;
    let links =
        (1..length).map(|link| format!("pub mod m{link} {{ pub use super::m{}::*; }}\n", link + 1));
    let links = String::from_iter(links);
    let parser = format!("{links}pub mod m{length} {{ pub fn parse() -> u8 {{ 1 }} }}\n");
    let app = "pub fn run() -> u8 { crate::parser::m1::parse() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    let directory = [("src/parser/mod.rs", parser.as_str())];
    assert_eq!(outgoing(app, &directory), used);
}
