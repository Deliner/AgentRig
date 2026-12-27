use super::namesakes::outgoing;
use serde_json::json;

const PARSE_TWICE: &[(&str, &str)] = &[
    (
        "src/parser/mod.rs",
        "pub mod parse;\npub use parse::parse;\n",
    ),
    (
        "src/parser/parse.rs",
        "pub fn parse() -> u8 { 1 }\npub fn load() -> u8 { 2 }\npub const LIMIT: u8 = 2;\npub struct Held { pub value: u8 }\n",
    ),
];

const GIVEN: [(&str, &str); 2] = [
    ("src/parser/mod.rs", "mod lexer;\npub use lexer::*;\n"),
    (
        "src/parser/lexer.rs",
        "pub fn token(size: u8) -> u8 { size }\npub fn other() -> u8 { 1 }\n",
    ),
];
const GIVEN_BY_ENTRY: &str = "src/app/mod.rs:1 uses src/parser/mod.rs";
const GIVEN_BY_FILE: &str = "src/app/mod.rs:3 uses src/parser/lexer.rs";
const ENTRY: &str = "src/parser/mod.rs";
const BODY: &str = "src/parser/parse.rs";
const USES: [(&str, &[&str]); 12] = [
    ("parse::load()", &[BODY, BODY]),
    ("parse()", &[ENTRY]),
    ("None.unwrap_or_else(parse)", &[ENTRY]),
    ("format!(\"{}\", parse()).len() as u8", &[ENTRY]),
    (
        "format!(\"{}\", parse /* called */ ()).len() as u8",
        &[ENTRY],
    ),
    ("loaded!(parse)", &[BODY]),
    ("parse() + parse::load()", &[ENTRY, BODY]),
    (
        "{ use crate::parser::parse::{self}; parse::load() + parse() }",
        &[ENTRY, BODY],
    ),
    (
        "{ let parse::Held { value } = parse::Held { value: 1 }; value + parse() }",
        &[ENTRY, BODY],
    ),
    (
        "vec![{ let parse::Held { value } = parse::Held { value: 1 }; value + parse() }][0]",
        &[ENTRY, BODY],
    ),
    (
        "match parse::load() { parse::LIMIT => parse(), _ => 1 }",
        &[ENTRY, BODY],
    ),
    (
        "[parse::Held { value: 1 }].map(|held: parse::Held| held.value + parse())[0]",
        &[ENTRY, BODY],
    ),
];

#[test]
fn an_import_of_two_namesakes_counts_on_what_the_file_does_with_the_name() {
    for (used, files) in USES {
        let app = format!(
            "use crate::parser::parse;\n\
             macro_rules! loaded {{ ($name:ident) => {{ $name::load() }} }} pub fn run() -> u8 {{ {used} }}\n"
        );
        let lines = (1..).zip(files);
        let expected = lines.map(|(line, file)| format!("src/app/mod.rs:{line} uses {file}"));
        let expected = Vec::from_iter(expected);
        let found = outgoing(&app, PARSE_TWICE);
        assert_eq!(found, json!({ "src/parser": expected }), "{used}");
    }
}

#[test]
fn a_call_that_names_its_types_is_a_call() {
    let directory = [
        PARSE_TWICE[0],
        (BODY, "pub fn parse<T: Default>() -> T { T::default() }\n"),
    ];
    let app = "use crate::parser::parse;\npub fn run() -> u8 { parse::<u8>() }\n";
    let entry = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    assert_eq!(outgoing(app, &directory), entry);
}

#[test]
fn a_word_with_a_bracket_in_text_that_is_no_code_is_no_call() {
    let directory = [
        ("src/parser/mod.rs", "pub mod any;\npub use any::any;\n"),
        (
            "src/parser/any.rs",
            "pub fn any() -> u8 { 1 }\npub fn load() -> u8 { 2 }\n",
        ),
    ];
    let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses src/parser/any.rs"));
    let used = json!({ "src/parser": used });
    for app in [
        "use crate::parser::any;\n#[cfg(any(unix, windows))] pub fn run() -> u8 { any::load() }\n",
        "use crate::parser::any;\npub fn run() -> u8 { any::load() }\n\
         macro_rules! made { () => { #[cfg(any(unix, windows))] fn made() {} } } made!();\n",
        "use crate::parser::any;\npub fn run() -> u8 { if std::cfg!(any(unix, windows)) { any::load() } else { 1 } }\n",
        "use crate::parser::any;\npub fn run() -> u8 { vec![if cfg!(any(unix)) { any::load() } else { 1 }][0] }\n",
        "use crate::parser::any;\npub fn run() -> u8 { any::load() + stringify!(any(1)).len() as u8 }\n",
    ] {
        assert_eq!(outgoing(app, &directory), used, "{app}");
    }
}

const LOCAL_NAMES: [&str; 25] = [
    "{ let parse = parse::load(); show(parse) }",
    "{ let mut parse = parse::load(); parse += 1; show(parse) }",
    "{ let (parse, _) = (parse::load(), 1); show(parse) }",
    "{ let Some(parse) = Some(parse::load()) else { return 1 }; show(parse) }",
    "{ let Held { parse } = Held { parse: parse::load() }; show(parse) }",
    "{ fn inner(parse: u8) -> u8 { show(parse) } inner(parse::load()) }",
    "[parse::load()].map(|parse| show(parse))[0]",
    "[parse::load()].map(|parse: u8| show(parse))[0]",
    "[(parse::load(), 1)].map(|(parse, _)| show(parse))[0]",
    "[1].iter().fold(parse::load(), |parse, _| show(parse))",
    "apply(|_, parse, _| show(parse)) + parse::load()",
    "match parse::load() { parse => show(parse) }",
    "match Some(parse::load()) { Some(parse) => show(parse), None => 0 }",
    "if let Some(parse) = Some(parse::load()) { show(parse) } else { 0 }",
    "matches!(Some(parse::load()), Some(parse) if parse > 1).into()",
    "{ let mut held = Some(parse::load()); while let Some(parse) = held { held = None; show(parse); } 1 }",
    "{ for parse in [parse::load()] { show(parse); } 1 }",
    "{ fn parse() -> u8 { 1 } parse() + parse::load() }",
    "{ fn parse() -> u8 { 1 } parse::load() }",
    "{ extern \"C\" { fn parse(value: u8) -> u8; } parse::load() + unsafe { parse(1) } }",
    "{ const parse: fn() -> u8 = parse::load; parse() }",
    "{ static parse: fn() -> u8 = parse::load; parse() }",
    "parse::load() + { struct parse(u8); parse(1).0 }",
    "parse::load() + { struct parse; drop(parse); 1 }",
    "{ fn held<const parse: u8>() -> u8 { show(parse) } held::<1>() + parse::load() }",
];

#[test]
fn a_name_given_again_inside_a_function_is_no_use_of_the_imported_one() {
    let imported = |used: &str| {
        let app = format!(
            "use crate::parser::parse;\npub fn run() -> u8 {{ {used} }}\n\
             fn show(value: u8) -> u8 {{ value }}\nfn apply(taken: fn(u8, u8, u8) -> u8) -> u8 {{ taken(1, 2, 3) }}\n\
             struct Held {{ parse: u8 }}\nimpl Held {{ const parse: u8 = 1; }}\n\
             pub struct Kept<const SIZE: u8>;\nimpl<const parse: u8> Kept<{{ parse }}> {{ pub fn value() -> u8 {{ show(parse) }} }}\n\
             pub trait Given<const parse: u8> {{ fn given() -> u8 {{ show(parse) }} }}\n"
        );
        outgoing(&app, PARSE_TWICE)
    };
    let body = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses {BODY}"));
    for used in LOCAL_NAMES {
        for used in [used, &format!("vec![{used}][0]")] {
            assert_eq!(imported(used), json!({ "src/parser": body }), "{used}");
        }
    }
    for used in [
        "{ let parse = parse(); show(parse) }",
        "if let Some(parse) = Some(parse()) { show(parse) } else { 0 }",
        "{ for parse in [parse()] { show(parse); } 1 }",
        "{ let one = { let parse = 1; show(parse) }; one + parse() }",
        "{ let held = Held { parse: 1 }; vec![held.parse | parse()][0] }",
        "vec![Held::parse | parse()][0]",
        "{ struct parse { value: u8 } parse { value: 1 }.value + parse() }",
        "{ struct Sized<const parse: u8>; parse() }",
        "{ fn given(taken: fn(parse: u8) -> u8) -> u8 { taken(parse()) } given(show) }",
        "{ trait Read { fn read(&self, parse: u8) -> u8; fn all(&self) -> u8 { self.read(parse()) } } 1 }",
        "if let Some(parse) = Some(1) { show(parse) } else { parse() }",
        "if let Some(parse) = Some(1) { show(parse) } else if true { parse() } else { 0 }",
    ] {
        let entry = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
        assert_eq!(imported(used), entry, "{used}");
    }
}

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

struct Taken {
    outer: &'static str,
    inner: &'static str,
    uses: &'static [(usize, &'static str)],
}

const TAKEN: [Taken; 7] = [
    Taken {
        outer: "parse()",
        inner: "use crate::parser::parse;\npub fn run() -> u8 { parse::load() }",
        uses: &[(1, ENTRY), (4, BODY), (5, BODY)],
    },
    Taken {
        outer: "parse::load()",
        inner: "use crate::parser::parse;\npub fn run() -> u8 { parse() }",
        uses: &[(1, BODY), (2, BODY), (4, ENTRY)],
    },
    Taken {
        outer: "parse::load()",
        inner: "fn parse() -> u8 { 1 }\npub fn run() -> u8 { parse() }",
        uses: &[(1, BODY), (2, BODY)],
    },
    Taken {
        outer: "1",
        inner: "use super::*;\npub fn run() -> u8 { parse() }",
        uses: &[(1, ENTRY)],
    },
    Taken {
        outer: "1",
        inner: "pub fn run() -> u8 { use super::*; parse() }",
        uses: &[(1, ENTRY)],
    },
    Taken {
        outer: "parse::load()",
        inner: "use crate::parser::parse::*;\npub fn run() -> u8 { parse() }",
        uses: &[(1, BODY), (2, BODY), (4, BODY)],
    },
    Taken {
        outer: "parse::load() + { use crate::parser::parse::*; parse() }",
        inner: "",
        uses: &[(1, BODY), (2, BODY)],
    },
];

#[test]
fn a_call_is_a_use_of_the_import_that_its_scope_takes_the_name_from() {
    for Taken { outer, inner, uses } in TAKEN {
        let app = format!(
            "use crate::parser::parse;\npub fn run() -> u8 {{ {outer} }}\npub mod inner {{\n{inner}\n}}\n"
        );
        let used = uses
            .iter()
            .map(|(line, file)| format!("src/app/mod.rs:{line} uses {file}"));
        let used = json!({ "src/parser": Vec::from_iter(used) });
        assert_eq!(outgoing(&app, PARSE_TWICE), used, "{app}");
    }
}

#[test]
fn a_struct_that_its_name_builds_stands_before_a_function_of_a_wildcard() {
    for (declared, used, by_file) in [
        ("struct token(u8);", "self::token(1).0", None),
        ("struct token;", "{ let _ = self::token; 1 }", None),
        ("struct token(u8);", "vec![self::token(1)][0].0", None),
        (
            "struct token { size: u8 }",
            "self::token(1)",
            Some(GIVEN_BY_FILE),
        ),
        ("enum token {}", "self::token(1)", Some(GIVEN_BY_FILE)),
    ] {
        let app = format!(
            "use crate::parser::*;\n{declared}\npub fn run() -> u8 {{ other() + {used} }}\n"
        );
        let expected = Vec::from_iter([GIVEN_BY_ENTRY].into_iter().chain(by_file));
        assert_eq!(
            outgoing(&app, &GIVEN),
            json!({ "src/parser": expected }),
            "{app}"
        );
    }
}

#[test]
fn a_path_in_the_place_of_a_type_means_no_function() {
    for (declared, used) in [
        (
            "struct token { size: u8 }",
            "fn size(one: &self::token) -> u8 { one.size }",
        ),
        (
            "struct token { size: u8 }",
            "fn size() -> u8 { self::token { size: 1 }.size }",
        ),
        (
            "enum token { One }",
            "mod inner { fn size(_: super::token) {} }",
        ),
        ("trait token {}", "impl self::token for u8 {}"),
        ("type token = u8;", "fn size() -> self::token { other() }"),
    ] {
        let app =
            format!("use crate::parser::*;\n{declared}\n{used} pub fn run() -> u8 {{ other() }}\n");
        let expected = json!({"src/parser": [GIVEN_BY_ENTRY]});
        assert_eq!(outgoing(&app, &GIVEN), expected, "{app}");
    }
}
