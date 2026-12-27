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

const ENTRY: &str = "src/parser/mod.rs";
const BODY: &str = "src/parser/parse.rs";
const USES: [(&str, &[&str]); 11] = [
    ("parse::load()", &[BODY, BODY]),
    ("parse()", &[ENTRY]),
    ("None.unwrap_or_else(parse)", &[ENTRY]),
    ("format!(\"{}\", parse()).len() as u8", &[ENTRY]),
    (
        "format!(\"{}\", None.unwrap_or_else(parse)).len() as u8",
        &[ENTRY],
    ),
    ("loaded!(parse)", &[BODY]),
    ("parse() + parse::load()", &[ENTRY, BODY]),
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
fn a_word_with_a_bracket_in_an_attribute_is_no_call() {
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
    ] {
        assert_eq!(outgoing(app, &directory), used, "{app}");
    }
}

const LOCAL_NAMES: [&str; 14] = [
    "{ let parse = parse::load(); show(parse) }",
    "{ let Held { parse } = Held { parse: parse::load() }; show(parse) }",
    "{ fn inner(parse: u8) -> u8 { show(parse) } inner(parse::load()) }",
    "[parse::load()].map(|parse| show(parse))[0]",
    "match parse::load() { parse => show(parse) }",
    "if let Some(parse) = Some(parse::load()) { show(parse) } else { 0 }",
    "{ let mut held = Some(parse::load()); while let Some(parse) = held { held = None; show(parse); } 1 }",
    "{ for parse in [parse::load()] { show(parse); } 1 }",
    "{ fn parse() -> u8 { 1 } parse() + parse::load() }",
    "vec![[parse::load()].map(|parse| show(parse))[0]][0]",
    "vec![{ let parse = parse::load(); show(parse) }][0]",
    "vec![{ for parse in [parse::load()] { show(parse); } 1 }][0]",
    "vec![[1].iter().fold(parse::load(), |parse, _| show(parse))][0]",
    "vec![[parse::load()].map(|parse: u8| show(parse))[0]][0]",
];

#[test]
fn a_name_given_again_inside_a_function_is_no_use_of_the_imported_one() {
    let imported = |used: &str| {
        let app = format!(
            "use crate::parser::parse;\npub fn run() -> u8 {{ {used} }}\n\
             fn show(value: u8) -> u8 {{ value }}\nstruct Held {{ parse: u8 }}\nimpl Held {{ const parse: u8 = 1; }}\n"
        );
        outgoing(&app, PARSE_TWICE)
    };
    let body = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses {BODY}"));
    for used in LOCAL_NAMES {
        assert_eq!(imported(used), json!({ "src/parser": body }), "{used}");
    }
    for used in [
        "{ let parse = parse(); show(parse) }",
        "if let Some(parse) = Some(parse()) { show(parse) } else { 0 }",
        "{ for parse in [parse()] { show(parse); } 1 }",
        "{ let one = { let parse = 1; show(parse) }; one + parse() }",
        "{ let held = Held { parse: 1 }; vec![held.parse | parse()][0] }",
        "vec![Held::parse | parse()][0]",
        "if let Some(parse) = Some(1) { show(parse) } else { parse() }",
        "if let Some(parse) = Some(1) { show(parse) } else if true { parse() } else { 0 }",
    ] {
        let entry = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
        assert_eq!(imported(used), entry, "{used}");
    }
}

#[test]
fn a_call_is_a_use_of_the_import_that_its_scope_takes_the_name_from() {
    let imported = "use crate::parser::parse;\n";
    for (outer, inner, files) in [
        (
            "parse()",
            "use crate::parser::parse;\npub fn run() -> u8 { parse::load() }",
            [(1, ENTRY), (4, BODY), (5, BODY)].as_slice(),
        ),
        (
            "parse::load()",
            "use crate::parser::parse;\npub fn run() -> u8 { parse() }",
            &[(1, BODY), (2, BODY), (4, ENTRY)],
        ),
        (
            "parse::load()",
            "fn parse() -> u8 { 1 }\npub fn run() -> u8 { parse() }",
            &[(1, BODY), (2, BODY)],
        ),
        (
            "1",
            "use super::*;\npub fn run() -> u8 { parse() }",
            &[(1, ENTRY)],
        ),
    ] {
        let outer = format!("{imported}pub fn run() -> u8 {{ {outer} }}\n");
        let app = format!("{outer}pub mod inner {{\n{inner}\n}}\n");
        let used = files
            .iter()
            .map(|(line, file)| format!("src/app/mod.rs:{line} uses {file}"));
        let used = json!({ "src/parser": Vec::from_iter(used) });
        assert_eq!(outgoing(&app, PARSE_TWICE), used, "{app}");
    }
}
