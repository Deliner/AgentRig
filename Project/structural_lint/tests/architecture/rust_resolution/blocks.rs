use super::called_names::{BODY, ENTRY, PARSE_TWICE};
use super::namesakes::outgoing;
use serde_json::json;

const OPENED_INSIDE: [&str; 7] = [
    "let parse = 1; let one = { use crate::parser::parse; parse() }; one + parse",
    "let parse = inner(); fn inner() -> u8 { use crate::parser::parse; parse() } parse",
    "let parse = 1; let one = { use crate::parser::parse; None.unwrap_or_else(parse) }; one + parse",
    "let parse = 1; let one = { use crate::parser::parse; vec![parse()][0] }; one + parse",
    "for parse in [1] { use crate::parser::parse; return parse() + 1; } 1",
    "match Some(1) { Some(parse) => { use crate::parser::parse; parse() } None => 1 }",
    "[1].map(|parse| { use crate::parser::parse; parse() })[0]",
];

#[test]
fn a_name_given_outside_a_block_does_not_hide_the_import_of_the_block() {
    let used = |body: &str| outgoing(&format!("pub fn run() -> u8 {{ {body} }}\n"), PARSE_TWICE);
    let on = |file: &str| json!({ "src/parser": [format!("src/app/mod.rs:1 uses {file}")] });
    for body in OPENED_INSIDE {
        assert_eq!(used(body), on(ENTRY), "{body}");
    }
    let beside = "let parse = || 1; use crate::parser::parse; parse() + parse::load()";
    assert_eq!(used(beside), on(BODY));
}

#[test]
fn a_wildcard_in_a_block_brings_only_what_its_module_has() {
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod words;\npub enum Kind { One, Two }\n",
        ),
        (
            "src/parser/words.rs",
            "pub mod token { pub fn size() -> u8 { 1 } }\n",
        ),
    ];
    let variants = "use crate::parser::{Kind, words::token};\npub fn run(kind: Kind) -> u8 {\n\
        use Kind::*;\nmatch kind { One => token::size(), Two => 2 } }\n";
    let words = "src/parser/words.rs";
    let used = [(1, ENTRY), (1, words), (3, ENTRY), (4, words)];
    let used = used.map(|(line, file)| format!("src/app/mod.rs:{line} uses {file}"));
    let found = outgoing(variants, &directory);
    assert_eq!(found, json!({ "src/parser": used }));
    let above = "pub fn run() -> u8 { 1 }\npub mod inner { pub mod deep {\n\
        pub fn run() -> u8 { use super::super::*; use super::*; deep::other() + super::super::run() }\n\
        pub fn other() -> u8 { 1 } } }\n";
    assert_eq!(outgoing(above, &directory), json!({}));
}

#[test]
fn a_function_of_a_foreign_block_inside_a_function_is_unknown_to_the_file() {
    let app = "use crate::parser::*;\n\
        pub fn one() -> u8 { extern \"C\" { fn parse() -> u8; } unsafe { parse() } }\n\
        pub fn two() -> u8 { self::parse() }\n";
    let used = [1, 3].map(|line| format!("src/app/mod.rs:{line} uses {ENTRY}"));
    let directory = [(ENTRY, "pub fn parse() -> u8 { 1 }\n")];
    assert_eq!(outgoing(app, &directory), json!({ "src/parser": used }));
}

#[test]
fn a_function_in_a_block_sees_what_the_block_imports() {
    let parser = "pub fn run() -> u8 { 1 }\npub fn size() -> u8 { 1 }\n\
        pub mod words { pub fn run() -> u8 { 1 } }\n";
    let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses src/parser/mod.rs"));
    let used = json!({ "src/parser": used });
    for (import, call) in [
        (
            "crate::parser as near",
            "fn deep() -> u8 {\nnear::run() } deep()",
        ),
        (
            "crate::parser::*",
            "fn deep() -> u8 {\nwords::run() } deep()",
        ),
        ("crate::parser::*", "use words as near;\nnear::run()"),
        ("crate::parser::run", "\nuse run as near; near()"),
        ("crate::parser::*", "\nuse size as near; near()"),
    ] {
        let app = format!("pub fn run() -> u8 {{ use {import}; {call} }}\n");
        let found = outgoing(&app, &[("src/parser/mod.rs", parser)]);
        assert_eq!(found, used, "{app}");
    }
}

const ENDING_BLOCKS: [(&str, &[&str]); 13] = [
    (
        "pub fn run() -> crate::parser::Held { use crate::parser::Held; Held { size: 2, ..Held::base() } }",
        &[ENTRY],
    ),
    (
        "pub fn run() -> crate::parser::Kind { use crate::parser::{Held, Kind}; Held::base(); Kind::Held }",
        &[ENTRY],
    ),
    (
        "use crate::parser::Held; pub fn run(deep: bool) -> Held { if deep { Held { size: 1, ..Held::base() } } else { Held::base() } }",
        &[ENTRY],
    ),
    (
        "use crate::parser::Held; pub fn run() -> Held { (|| { Held::base(); Held { size: 1, deep: 2 } })() }",
        &[ENTRY],
    ),
    (
        "pub fn run() -> crate::parser::Held { use crate::parser::*; { Held::base(); Held { size: 1, deep: 2 } } }",
        &[ENTRY],
    ),
    (
        "use crate::parser::Kind; pub fn run() -> Kind { drop(String::new()); Kind::String }",
        &[ENTRY],
    ),
    (
        "use crate::parser::Kind; pub fn run() -> Kind { drop(Vec::<u8>::new()); Kind::Vec }",
        &[ENTRY],
    ),
    (
        "pub fn run() -> fn() -> u8 { use crate::parser::parse; parse::load(); parse::parse }",
        &[BODY],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::parse::{self}; fn parse() -> u8 { 1 } parse::load() + parse() }",
        &[BODY],
    ),
    (
        "pub fn run() -> u8 { fn parse() -> u8 { 1 } use crate::parser::parse::{self}; parse::load() + parse() }",
        &[BODY],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::parse::{self}; use crate::parser::size as parse; parse::load() + parse() }",
        &[BODY, ENTRY],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::size as parse; use crate::parser::parse::{self}; parse::load() + parse() }",
        &[ENTRY, BODY],
    ),
    (
        "pub fn run() -> u8 { use std::mem::drop as parse; use crate::parser::parse::{self}; parse(1); parse::load() }",
        &[BODY],
    ),
];

#[test]
fn a_block_that_ends_with_a_word_does_not_give_that_name() {
    let entry = "pub mod parse;\npub use parse::parse;\npub fn size() -> u8 { 1 }\n\
        pub enum Kind { Held, String, Vec }\npub struct Held { pub size: u8, pub deep: u8 }\n\
        impl Held { pub fn base() -> Self { Self { size: 1, deep: 1 } } }\n";
    for (app, files) in ENDING_BLOCKS {
        let used = files
            .iter()
            .map(|file| format!("src/app/mod.rs:1 uses {file}"));
        let used = json!({ "src/parser": Vec::from_iter(used) });
        let found = outgoing(&format!("{app}\n"), &[(ENTRY, entry), PARSE_TWICE[1]]);
        assert_eq!(found, used, "{app}");
    }
}

const FAR: &str = "src/parser/far.rs";
const NEAR: &str = "src/parser/near.rs";
const UNDER_A_WILDCARD: [(&str, &[(usize, &str)]); 11] = [
    (
        "use crate::parser::far;\npub fn run() -> u8 { use crate::parser::send as far;\nfar::one() + far() }",
        &[(1, FAR), (2, ENTRY), (3, FAR)],
    ),
    (
        "use crate::parser::far::tools;\npub fn run() -> u8 { use std::fs::*;\ntools::run() }",
        &[(1, FAR), (3, FAR)],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::near::*; use crate::parser::far::tools;\n\
         tools::run() + one() }",
        &[(1, NEAR), (1, FAR), (2, FAR)],
    ),
    (
        "pub fn run() -> u8 { struct Held; impl Held { fn check() -> u8 { 1 } } drop(Held::check()); {\n\
         use crate::parser::*;\nHeld::check() } }",
        &[(2, ENTRY), (3, ENTRY)],
    ),
    (
        "pub struct Held(u8);\nimpl Held { fn check() -> u8 { 1 }\n\
         pub fn run() -> u8 { use crate::parser::*;\nsend() + Self::check() } }",
        &[(3, ENTRY)],
    ),
    (
        "pub struct Held(u8);\nimpl Held { fn check() -> u8 { 1 }\n\
         pub fn run() -> u8 { use crate::parser::*;\nassert!(Self::check() > 0); send() } }",
        &[(3, ENTRY)],
    ),
    (
        "pub trait Held { fn check() -> u8;\nfn run() -> u8 { use crate::parser::*;\n\
         send() + Self::check() } }",
        &[(2, ENTRY)],
    ),
    (
        "pub trait Ask { fn ask() -> u8; }\npub fn run<T: Ask>() -> u8 { use crate::parser::*;\n\
         send() + T::ask() }",
        &[(2, ENTRY)],
    ),
    (
        "pub struct Held(u8);\nimpl Held { pub fn run() -> u8 { use crate::parser::*;\n\
         Held::check() } }",
        &[(2, ENTRY), (3, ENTRY)],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::far::*; {\nuse crate::parser::near::*;\n\
         tools::run() } }",
        &[(1, FAR), (2, NEAR), (3, NEAR)],
    ),
    (
        "use crate::parser::far::tools;\npub fn run() -> u8 { use tools as held; {\n\
         use crate::parser::near::*;\nheld::run() + one() } }",
        &[(1, FAR), (2, FAR), (3, NEAR), (4, FAR)],
    ),
];

#[test]
fn a_name_is_sought_under_the_wildcards_of_the_place_that_writes_it() {
    let entry = "pub mod far;\npub mod near;\npub fn send() -> u8 { 1 }\npub struct Held;\n\
        impl Held { pub fn check() -> u8 { 2 } }\npub trait Ask { fn ask() -> u8 { 2 } }\n";
    let tools = "pub mod tools { pub fn run() -> u8 { 1 } }\npub fn one() -> u8 { 1 }\n";
    for (app, uses) in UNDER_A_WILDCARD {
        let used = uses.iter();
        let used = used.map(|(line, file)| format!("src/app/mod.rs:{line} uses {file}"));
        let used = json!({ "src/parser": Vec::from_iter(used) });
        let directory = [(ENTRY, entry), (FAR, tools), (NEAR, tools)];
        assert_eq!(outgoing(&format!("{app}\n"), &directory), used, "{app}");
    }
}

#[test]
fn a_block_with_many_wildcards_is_read_in_one_pass() {
    let modules = [
        "collections",
        "env",
        "fmt",
        "fs",
        "hash",
        "io",
        "net",
        "num",
        "path",
        "process",
        "thread",
        "time",
    ];
    let wildcards = modules.map(|name| format!("use std::{name}::*; "));
    let wildcards = String::from_iter(wildcards);
    let app = format!("pub fn run() -> u8 {{ {wildcards}use crate::parser::*;\ntools::run() }}\n");
    let parser = "pub mod tools { pub fn run() -> u8 { 1 } }\n";
    let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses {ENTRY}"));
    let found = outgoing(&app, &[(ENTRY, parser)]);
    assert_eq!(found, json!({ "src/parser": used }));
}
