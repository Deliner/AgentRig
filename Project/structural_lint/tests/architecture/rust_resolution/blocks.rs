use super::called_names::{BODY, ENTRY, PARSE_TWICE};
use super::crates::peer;
use super::namesakes::{outgoing, outgoing_of, used_outside};
use serde_json::{Value, json};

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
const UNDER_A_WILDCARD: [(&str, &[(usize, &str)]); 13] = [
    (
        "use crate::parser::Ask;\npub struct Kept<D>(pub D);\nimpl<D> Kept<D> { pub fn run() -> u8 where D: Ask {\nD::ask() } }",
        &[(1, ENTRY), (4, ENTRY)],
    ),
    (
        "pub fn run<D: crate::parser::Ask>(_: D) -> u8 { fn deep<D: Default>() -> D {\nD::default() } deep::<u8>() }",
        &[(1, ENTRY)],
    ),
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

const OWN_TO_A_BLOCK: [(&str, &[(usize, &str)]); 15] = [
    (
        "pub fn run() -> u8 { #[cfg(windows)] { unsafe extern \"C\" { type Near; fn new() -> Near; } Near::open(); } 1 }",
        &[],
    ),
    (
        "use crate::parser::far as words;\npub fn run() -> u8 { enum Kind { One } use Kind::*; drop(One);\nwords::one() }",
        &[(1, FAR), (3, FAR)],
    ),
    (
        "pub fn run() -> bool { enum Kind { One } use Kind as Near; matches!(Near::One, Near::One) }",
        &[],
    ),
    (
        "pub fn run() -> u8 { enum Kind { One } use Kind as Near; match Near::One { Near::One => 1 } }",
        &[],
    ),
    (
        "pub fn run() -> u8 { enum Kind { One, Two } use Kind::{self as Near, *}; match One { Near::One => 1, Two => 2 } }",
        &[],
    ),
    (
        "pub fn run() -> u8 { trait Near { const N: u8 = 1; } impl Near for u8 {} fn deep<T: Near>(_: T) -> u8 { T::N } deep(1u8) }",
        &[],
    ),
    (
        "pub fn run() -> u8 { trait Near { const N: u8 = 1; } impl Near for u8 {} fn deep<T>(_: T) -> u8 where T: Near { T::N } deep(1u8) }",
        &[],
    ),
    (
        "pub fn run() -> u8 { trait Near { const N: u8 = 1; } impl Near for u8 {} struct Of<T>(T); impl<T: Near> Of<T> { fn size(&self) -> u8 { T::N } } Of(1u8).size() }",
        &[],
    ),
    (
        "pub fn run() { trait Near { const N: u8 = 1; } impl Near for u8 {} fn deep<T: Near>(_: T) { assert_eq!(T::N, 1); } deep(1u8) }",
        &[],
    ),
    (
        "use crate::parser::Ask;\npub fn run<T: Ask>() -> u8 { T::ask() }\npub fn near() -> u8 { trait Ask { const N: u8 = 1; } impl Ask for u8 {} fn deep<T: Ask>(_: T) -> u8 {\nT::N } deep(1u8) }",
        &[(1, ENTRY), (2, ENTRY)],
    ),
    (
        "use crate::parser::far as Kind;\npub fn run() -> u8 { Kind::one() }\npub fn near() -> u8 { enum Kind { One } use Kind as Near;\nmatch Near::One { Near::One => 1 } }",
        &[(1, FAR), (2, FAR)],
    ),
    (
        "use crate::parser::far as Kind;\npub fn run() -> u8 { Kind::one() }\npub fn near() -> u8 { enum Kind { One } use Kind::*;\nmatch One { One => 1 } }",
        &[(1, FAR), (2, FAR)],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::*;\nuse far::*;\ntools::run() }",
        &[(1, ENTRY), (2, FAR), (3, FAR)],
    ),
    (
        "pub fn run() -> u8 { use words::one as words;\nuse crate::parser::far as words;\nwords() }",
        &[(1, FAR), (2, FAR)],
    ),
    (
        "use crate::parser as words;\npub fn run() -> u8 { #[cfg(unix)] use words::far as words;\n#[cfg(not(unix))] use words::near as words;\nwords::one() }",
        &[(1, ENTRY), (2, FAR), (3, NEAR), (4, FAR), (4, NEAR)],
    ),
];

#[test]
fn a_name_is_sought_under_the_wildcards_of_the_place_that_writes_it() {
    let entry = "pub mod far;\npub mod near;\npub fn send() -> u8 { 1 }\npub struct Held;\n\
        impl Held { pub fn check() -> u8 { 2 } }\npub trait Ask { fn ask() -> u8 { 2 } }\n";
    let tools = "pub mod tools { pub fn run() -> u8 { 1 } }\npub fn one() -> u8 { 1 }\n";
    let directory = [(ENTRY, entry), (FAR, tools), (NEAR, tools)];
    for (app, uses) in UNDER_A_WILDCARD.into_iter().chain(OWN_TO_A_BLOCK) {
        assert_eq!(outgoing(&format!("{app}\n"), &directory), on(uses), "{app}");
    }
}

fn on(uses: &[(usize, &str)]) -> Value {
    let used = uses.iter();
    let used = used.map(|(line, file)| format!("src/app/mod.rs:{line} uses {file}"));
    match uses {
        [] => json!({}),
        _ => json!({ "src/parser": Vec::from_iter(used) }),
    }
}

const THROUGH_A_LINE_OF_A_BLOCK: [(&str, &[(usize, &str)]); 10] = [
    (
        "pub fn run() -> u8 { use crate::parser::parse;\nuse parse as other;\nother() }",
        &[(1, ENTRY), (2, ENTRY)],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::parse;\nvec![parse::load()][0] }",
        &[(1, BODY), (2, BODY)],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::parse;\nuse parse::load;\nload() }",
        &[(1, BODY), (2, BODY)],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::parse;\nuse parse::*;\nload() }",
        &[(1, BODY), (2, BODY)],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::parse;\nuse parse as other;\nvec![other::load()][0] }",
        &[(1, BODY), (2, BODY), (3, BODY)],
    ),
    (
        "pub fn run() -> u8 { use crate::parser::parse; {\nuse crate::parser::size as parse;\nparse() + parse::load() } }",
        &[(1, BODY), (2, ENTRY), (3, BODY)],
    ),
    (
        "pub fn run() -> u8 { let one = { use crate::parser::parse; parse() };\nlet two = { use crate::parser::parse;\nvec![parse::load()][0] }; one + two }",
        &[(1, ENTRY), (2, BODY), (3, BODY)],
    ),
    (
        "use crate::parser::parse;\npub fn run() -> u8 { use crate::parser::size as parse;\nlet one = { use parse::*; load() }; one + parse() }",
        &[(1, BODY), (2, ENTRY), (3, BODY)],
    ),
    (
        "use crate::parser::parse;\npub fn run() -> u8 { use crate::parser::size as parse;\nuse parse::*; load() + parse() }",
        &[(1, BODY), (2, ENTRY), (3, BODY)],
    ),
    (
        "use crate::parser::parse;\npub fn run() -> u8 { use crate::parser::parse;\nparse() }",
        &[(1, ENTRY), (1, BODY), (2, ENTRY)],
    ),
];

#[test]
fn an_import_of_a_block_is_a_module_where_a_path_goes_through_it() {
    let entry = "pub mod parse;\npub use parse::parse;\npub fn size() -> u8 { 1 }\n";
    let directory = [(ENTRY, entry), PARSE_TWICE[1]];
    for (app, uses) in THROUGH_A_LINE_OF_A_BLOCK {
        assert_eq!(outgoing(&format!("{app}\n"), &directory), on(uses), "{app}");
    }
}

#[test]
fn a_name_that_a_block_gives_again_is_followed_once() {
    let nested = "{ use parse::parse; ".repeat(40);
    let closed = "} ".repeat(40);
    let nested =
        format!("use crate::parser::parse;\npub fn run() -> u8 {{ {nested}parse() {closed}}}\n");
    assert_eq!(outgoing(&nested, PARSE_TWICE), on(&[(1, BODY), (2, BODY)]));
    let twice = (1..40).map(|number| {
        let line = format!("use n{near} as n{number};", near = number - 1);
        format!("#[cfg(unix)] {line} #[cfg(not(unix))] {line}")
    });
    let twice = String::from_iter(twice);
    let chain =
        format!("pub fn run() -> u8 {{ use crate::parser as n0; {twice}\nn39::parse() }}\n");
    assert_eq!(outgoing(&chain, PARSE_TWICE), on(&[(1, ENTRY), (2, ENTRY)]));
    let modules = (0..40).map(|number| format!("pub mod m{number} {{}} "));
    let wildcards = (0..40).map(|number| format!("use m{number}::*; "));
    let [modules, wildcards] = [String::from_iter(modules), String::from_iter(wildcards)];
    let beside = format!(
        "{modules}\npub fn run() -> u8 {{ {wildcards} use crate::parser::*;\nparse::load() }}\n"
    );
    assert_eq!(outgoing(&beside, PARSE_TWICE), on(&[(2, ENTRY), (3, BODY)]));
}

const BESIDE_A_BLOCK: [(&str, &[&str]); 4] = [
    (
        "pub enum deep { One }\npub fn run() -> u8 { use deep::*;\nlet _ = One;\nfn inner() -> u8 {\n\
         use peer::*;\ndeep::run() }\ninner() }\n",
        &["5 uses src/b/mod.rs", "6 uses src/b/deep.rs"],
    ),
    (
        "use std::collections::*;\npub fn run() -> usize { use peer::*; HashMap::<u8, u8>::new().len() }\n",
        &["2 uses src/b/mod.rs"],
    ),
    (
        "macro_rules! made { ($name:ident) => { pub struct $name; impl $name { pub fn run() {} } } }\n\
         made!(Other);\npub fn run() { use peer::*; Other::run() }\n",
        &["3 uses src/b/mod.rs"],
    ),
    (
        "pub mod words { pub use peer::*; }\nuse words::*;\n\
         pub fn run() -> u8 { use std::fmt::*; deep::run() }\n",
        &["1 uses src/b/mod.rs", "3 uses src/b/deep.rs"],
    ),
];

#[test]
fn a_wildcard_of_a_crate_in_a_block_leaves_the_names_of_the_file() {
    for (source, uses) in BESIDE_A_BLOCK {
        let consumer = peer(source);
        consumer.external("rust: [std, peer]");
        consumer.target("pub mod deep;\n");
        consumer.write("src/b/deep.rs", "pub fn run() -> u8 { 1 }\n");
        consumer.contract("src/b");
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        consumer.passes();
        let used = Vec::from_iter(uses.iter().map(|used| format!("src/a/mod.rs:{used}")));
        let found = used_outside(&consumer, "src/a");
        assert_eq!(found, json!({ "src/b": used }), "{source}");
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
    let wildcards = String::from_iter(wildcards).repeat(2);
    let app = format!("pub fn run() -> u8 {{ {wildcards}use crate::parser::*;\ntools::run() }}\n");
    let parser = "pub mod tools { pub fn run() -> u8 { 1 } }\n";
    let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses {ENTRY}"));
    let found = outgoing(&app, &[(ENTRY, parser)]);
    assert_eq!(found, json!({ "src/parser": used }));
}

#[test]
fn a_nested_block_that_opens_its_own_module_sees_the_names_of_the_file_first() {
    let files = [
        (ENTRY, "pub mod far;\npub mod near;\n"),
        (FAR, "pub mod text { pub fn run() -> u8 { 1 } }\n"),
        (NEAR, "pub mod text { pub fn run() -> u8 { 2 } }\n"),
    ];
    for outer in [
        "use crate::parser::far::*;",
        "use crate::parser::far::text;",
    ] {
        let app = format!(
            "use crate::parser::near::text;\npub fn run() -> u8 {{ {outer}\n\
             {{ use self::*;\ntext::run() }} }}\n"
        );
        let used = json!({ "src/parser": [
            format!("src/app/mod.rs:1 uses {NEAR}"),
            format!("src/app/mod.rs:2 uses {FAR}"),
            format!("src/app/mod.rs:4 uses {NEAR}"),
        ] });
        assert_eq!(outgoing(&app, &files), used, "{app}");
    }
}

#[test]
fn an_import_counts_on_a_meaning_that_only_another_import_takes() {
    let parser = "pub mod parse;\npub use crate::words::parse;\n";
    let body = "pub mod deep { pub struct Low; }\n";
    let words = ("src/words/mod.rs", "pub fn parse() -> u8 { 1 }\n");
    let library = "pub mod app;\npub mod parser;\npub mod words;\n";
    for taken in [
        "use parse::deep::Low as _;",
        "pub use parse::deep::*;",
        "pub use parse::*;",
    ] {
        let app = format!("use crate::parser::parse;\n{taken}\npub fn run() -> u8 {{ parse() }}\n");
        let own = [("src/parser/mod.rs", parser), (BODY, body), words];
        let found = outgoing_of(library, &app, &own);
        let used = [(1, ENTRY), (1, BODY), (2, BODY)];
        let used = used.map(|(line, file)| format!("src/app/mod.rs:{line} uses {file}"));
        assert_eq!(found, json!({ "src/parser": used }), "{taken}");
    }
}
