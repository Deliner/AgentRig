use super::project::{library, used, written};
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::rust_resolution::used_outside;
use serde_json::{Value, json};

const ID: &str = "std::process::id";
const FUNCTION_AND_MODULE: &str = "[[pub use crate::two::n;]] pub mod n;\n";
const FACADE: &str = "[[pub use crate::two::n;]] pub fn k() -> u8 { 1 }\n";
const NESTED: &str = "pub mod n { pub mod k { pub fn go() -> u8 { 1 } } }\n";
const FUNCTION: &str = "pub fn n() -> u8 { 1 }\n";
const INNER: &str =
    "pub fn go() -> u8 { 1 }\npub enum Kind { One }\nimpl Kind { pub fn go() -> u8 { 1 } }\n";

struct Twin {
    one: &'static str,
    two: &'static str,
    ask: &'static str,
}

const TWINS: [Twin; 31] = [
    Twin {
        one: "pub mod n;\n",
        two: FUNCTION,
        ask: "use crate::one::*;\n[[pub use n::{self};]]\n",
    },
    Twin {
        one: "pub mod n;\n",
        two: FUNCTION,
        ask: "[[use crate::one::*;]]\n[[pub use n::{self, Kind};]]\n",
    },
    Twin {
        one: "[[pub use crate::two::*;]]\n",
        two: "pub mod n { pub mod k { pub fn go() -> u8 { 1 } } } [[pub use crate::two::n::*;]]\n",
        ask: "[[use crate::one::k::*;]]\npub fn run() -> u8 {\ngo() }\n",
    },
    Twin {
        one: "pub mod k { pub fn go() -> u8 { 1 } }\n",
        two: "pub fn n() -> u8 { 1 } pub mod n { pub mod k { pub fn go() -> u8 { 1 } } }\n",
        ask: "use crate::one::k;\npub fn run() -> u8 {\n[[use crate::two::n::*;]]\nk::go() }\n",
    },
    Twin {
        one: "[[pub use crate::two::n;]]\n",
        two: FUNCTION,
        ask: "use crate::two::n;\npub fn run() -> u8 {\n[[use crate::one::n;]]\nn() }\n",
    },
    Twin {
        one: "pub use std::process; [[pub use crate::two::process;]]\n",
        two: "pub fn process() -> u8 { 1 }\n",
        ask: "use crate::one::process;\npub fn run() -> u8 {\nlet _ = process::id(); process() }\n",
    },
    Twin {
        one: "[[pub use crate::two::*;]] pub mod n;\n",
        two: "pub mod n;\n",
        ask: "[[use crate::one::*;]]\npub fn run() -> u8 {\nn::go() }\n",
    },
    Twin {
        one: "[[use crate::two::*;]] pub use crate::two::*;\n",
        two: "pub mod n;\n",
        ask: "pub fn run() -> u8 {\ncrate::one::n::go() }\n",
    },
    Twin {
        one: "pub use crate::two::*; [[use crate::two::*;]]\n",
        two: "pub mod n;\n",
        ask: "use crate::one::n;\npub fn run() -> u8 {\nn::go() }\n",
    },
    Twin {
        one: "pub mod n;\n",
        two: "pub mod s { pub fn go() -> u8 { 1 } }\n",
        ask: "[[use crate::one::n::Kind as s;]]\npub fn run() -> u8 {\n[[use crate::two::s;]]\n[[s::go()]] }\n",
    },
    Twin {
        one: FUNCTION_AND_MODULE,
        two: FUNCTION,
        ask: "use crate::one::n;\npub fn run() -> u8 {\nn() }\n",
    },
    Twin {
        one: FUNCTION_AND_MODULE,
        two: FUNCTION,
        ask: "pub fn run() -> u8 {\nuse crate::one::n;\nlet made = n; made() }\n",
    },
    Twin {
        one: "[[pub use crate::two::*;]] pub mod n;\n",
        two: FUNCTION,
        ask: "use crate::one::n;\npub fn run() -> u8 {\nn() }\n",
    },
    Twin {
        one: FACADE,
        two: NESTED,
        ask: "use crate::one::n::k;\nuse crate::one::k;\npub fn run() -> u8 {\nk::go() + k() }\n",
    },
    Twin {
        one: FACADE,
        two: NESTED,
        ask: "use crate::one::k;\nuse crate::one::n::k;\npub fn run() -> u8 {\nk::go() + k() }\n",
    },
    Twin {
        one: FACADE,
        two: NESTED,
        ask: "use crate::one::n::k;\npub fn run() -> u8 {\nuse crate::one::k;\nk::go() + k() }\n",
    },
    Twin {
        one: FACADE,
        two: NESTED,
        ask: "[[use crate::one::n::k;]]\npub fn run() -> u8 {\n[[use crate::one::k;]]\nk::go() }\n",
    },
    Twin {
        one: "pub mod n;\n",
        two: FUNCTION,
        ask: "use crate::one::*;\n[[use n::{self as s};]]\n",
    },
    Twin {
        one: "pub mod n;\n",
        two: FUNCTION,
        ask: "use crate::one::*;\n[[use n as s;]]\n",
    },
    Twin {
        one: "pub mod n;\n",
        two: FUNCTION,
        ask: "use crate::one::*;\npub fn run() -> u8 {\n[[use n::{self, Kind};]]\nKind::go() }\n",
    },
    Twin {
        one: "pub enum n { K }\n",
        two: "pub mod n { pub const K: usize = 2; }\n",
        ask: "pub fn run() -> usize {\nuse crate::one::*;\n[[use crate::two::n;]]\n[[n::K]] }\n",
    },
    Twin {
        one: "[[pub use crate::two::n;]]\n",
        two: "pub mod n;\n",
        ask: "mod n {}\npub fn run() -> u8 {\nuse crate::one::*;\nn::go() }\n",
    },
    Twin {
        one: "[[pub use crate::two::*;]]\n",
        two: "pub mod n;\n",
        ask: "use crate::two as n;\npub fn run() -> u8 {\nuse crate::one::*;\nn::go() }\n",
    },
    Twin {
        one: "[[pub use crate::two::String;]]\n",
        two: "pub struct String; impl String { pub fn new() -> u8 { 1 } }\n",
        ask: "use crate::one::*;\npub fn run() -> u8 {\nString::new() }\n",
    },
    Twin {
        one: "[[pub use crate::two::*;]]\n",
        two: "pub mod n; pub mod k { pub fn go() -> u8 { 1 } }\n",
        ask: "use crate::two::*;\npub fn run() -> u8 {\nuse crate::one::n as k;\nk::go() }\n",
    },
    Twin {
        one: "pub mod n; [[pub use crate::one::n::*;]]\n",
        two: FUNCTION,
        ask: "[[use crate::one::n as s;]]\npub fn run() -> u8 { crate::two::n() }\n",
    },
    Twin {
        one: "[[pub use crate::two::n;]]\n",
        two: "pub mod n;\n",
        ask: "[[use crate::one::{n, n as s};]]\n",
    },
    Twin {
        one: "[[pub use crate::two::n;]] pub fn n() {}\npub mod s { pub mod n {} pub fn n() {} }\nuse crate::one::s::*;\n",
        two: "pub mod n;\n",
        ask: "pub fn run() -> u8 {\nuse crate::one::n;\n[[n::go()]] }\n",
    },
    Twin {
        one: "[[pub use crate::two::n;]]\npub use crate::two::s::*;\n",
        two: "pub mod n; pub mod s { pub mod n { pub const W: u8 = 1; } }\n",
        ask: "use crate::one::n;\npub fn run() -> u8 {\nn::go() }\n",
    },
    Twin {
        one: "pub mod n;\n",
        two: "pub mod n { pub mod go { pub const W: u8 = 1; } }\n",
        ask: "[[use crate::two::*;]]\n[[use crate::one::n;]]\npub mod inner {\nuse super::n;\npub fn run() -> u8 {\n[[n::go()]] } }\n",
    },
    Twin {
        one: "pub mod n { pub mod k { pub fn go() -> u8 { 1 } } }\n",
        two: "pub mod n { pub mod k {} pub fn k() -> u8 { 1 } }\n",
        ask: "use crate::one::n;\npub fn run() -> u8 {\nuse crate::two::*;\n[[n::k()]] }\npub fn far() -> u8 {\nn::k::go() }\n",
    },
];

fn in_texts(source: &str) -> String {
    source.replace("[[", "fore::pass! { ").replace("]]", " }")
}

fn in_code(source: &str) -> String {
    source.replace("[[", "").replace("]]", "")
}

fn asked(twin: &Twin, given: fn(&str) -> String) -> Value {
    let Twin { one, two, ask } = twin;
    let [one, two, ask] = [one, two, ask].map(|source| given(source));
    let mut files = vec![
        ("src/lib.rs", "pub mod ask; pub mod one; pub mod two;\n"),
        ("src/one/mod.rs", &one),
        ("src/two/mod.rs", &two),
        ("src/ask/mod.rs", &ask),
    ];
    for (place, module) in [("src/one/n.rs", &one), ("src/two/n.rs", &two)] {
        let declared = module.contains("mod n;");
        if declared {
            files.push((place, INNER));
        }
    }
    used(&files, "src/ask")
}

#[test]
fn a_facade_in_the_text_of_a_foreign_macro_leads_where_the_same_facade_in_code_leads() {
    for twin in &TWINS {
        let expected = asked(twin, in_code);
        assert_ne!(expected, json!({}), "{}{}", twin.one, twin.ask);
        assert_eq!(asked(twin, in_texts), expected, "{}{}", twin.one, twin.ask);
    }
}

#[test]
fn a_module_that_comes_back_through_facades_is_no_use_of_them() {
    let twin = Twin {
        one: "[[pub use crate::ask::k as n;]]\n",
        two: "pub use crate::one::n;\n",
        ask: "pub mod k { pub fn go() {} }\npub(crate) use crate::two::n;\n",
    };
    for given in [in_code, in_texts] {
        assert_eq!(asked(&twin, given), json!({}));
    }
}

#[test]
fn a_near_function_of_a_facade_in_a_text_leaves_a_disallowed_call_through_the_module() {
    let named = "[[pub use crate::two::process;]]";
    let far = "use std::process;";
    let near = "use crate::one::process;";
    for [far, facade, near] in [
        [far, named, near],
        [far, "[[pub use crate::two::*;]]", near],
        ["[[use std::process;]]", named, near],
        [far, named, "[[use crate::one::process;]]"],
    ] {
        let source = format!(
            "pub mod one {{ {facade} }}\npub mod two {{ pub fn process() -> u32 {{ 1 }} }}\n\
             pub mod ask {{ {far} pub fn run() -> u32 {{ {near}\nprocess::id() + process() }} }}\n"
        );
        for given in [in_code, in_texts] {
            let source = given(&source);
            let found = banned(&library(&source), &[ID]);
            assert_eq!(found, [format!("4 {ID}")], "{source}");
        }
    }
}

#[test]
fn a_disallowed_module_that_a_list_in_a_text_takes_by_itself_is_told() {
    let source = "pub mod ask { use std::*;\n[[pub use process::{self};]] }\n";
    for given in [in_code, in_texts] {
        let found = banned(&library(&given(source)), &["std::process"]);
        assert_eq!(found, ["2 std::process"]);
    }
}

#[test]
fn an_own_module_beside_a_wildcard_in_a_text_is_not_the_disallowed_one() {
    let source = "pub mod one { [[pub use std::*;]] pub mod process { pub fn id() -> u8 { 1 } } }\n\
                  pub mod ask { [[use crate::one::*;]] pub fn run() -> u8 { process::id() } }\n";
    let none: [String; 0] = [];
    for given in [in_code, in_texts] {
        assert_eq!(banned(&library(&given(source)), &[ID]), none);
    }
}

#[test]
fn a_near_wildcard_of_a_facade_in_a_text_hides_a_further_name_in_either_direction() {
    let [foreign, own] = ["std::process", "crate::two::process"];
    let banned_line = format!("4 {ID}");
    for (near, far, expected) in [(foreign, own, &[banned_line][..]), (own, foreign, &[])] {
        for facade in [near, "crate::three::*"] {
            let source = format!(
                "pub mod one {{ [[pub use {facade};]] }} pub mod three {{ pub use {near}; }}\n\
                 pub mod two {{ pub mod process {{ pub fn id() -> u32 {{ 1 }} }} }}\n\
                 pub mod ask {{ use {far}; pub fn run() -> u32 {{ use crate::one::*;\nprocess::id() }} }}\n"
            );
            for given in [in_code, in_texts] {
                let source = given(&source);
                let found = banned(&library(&source), &[ID]);
                assert_eq!(found, expected, "{source}");
            }
        }
    }
}

#[test]
fn a_foreign_function_leaves_the_paths_through_the_own_module_of_its_name() {
    let library = "pub mod ask; mod n;\nuse std::process::id as n;\npub fn run() -> u32 { n() }\n";
    let ask = "use super::*;\npub fn go() -> u8 {\nuse n::Kind;\nKind::go() }\n";
    let files = [
        ("src/lib.rs", library),
        ("src/n/mod.rs", INNER),
        ("src/ask/mod.rs", ask),
    ];
    let lines = [3, 4].map(|line| format!("src/ask/mod.rs:{line} uses src/n/mod.rs"));
    let found = used(&files, "src/ask");
    assert_eq!(found["src/n"], json!(lines), "{found}");
}

#[test]
fn a_function_that_a_text_opens_by_name_leaves_a_type_of_a_wildcard_to_the_text() {
    let twin = Twin {
        one: "pub struct n;\n",
        two: FUNCTION,
        ask: "use crate::one::*;\n[[use crate::two::n;]]\n[[pub fn run(_: n) {}]]\n",
    };
    let found = asked(&twin, in_texts);
    let link = json!("src/ask/mod.rs:1 uses src/one/mod.rs");
    let links = found["src/one"].as_array().expect("the wildcard counts");
    assert!(links.contains(&link), "{found}");
}

fn asked_beside_a_foreign_name(two: &str, ask: &str) -> Value {
    let library = "macro_rules! own { ($($text:tt)*) => { $($text)* } }\n\
                   pub mod ask; pub mod deps; pub mod two;\n";
    let consumer = written(&[
        ("src/lib.rs", library),
        ("src/deps/mod.rs", "pub use serde::Error;\n"),
        ("src/two/mod.rs", two),
        ("src/ask/mod.rs", ask),
    ]);
    let calls_a_foreign_macro = two.contains("fore::");
    consumer.external(match calls_a_foreign_macro {
        true => "rust: [std, serde, fore]",
        false => "rust: [std, serde]",
    });
    consumer.passes();
    used_outside(&consumer, "src/ask")
}

#[test]
fn an_own_type_stands_beside_the_line_of_the_derive_of_its_name_wherever_both_are_written() {
    let ask = "use crate::two::Error as T;\npub fn run() -> u8 {\nlet _ = T::One;\ncrate::two::Error::go() }\n";
    let own = "#[derive(Debug, Error)] pub enum Error { One }";
    let methods = "impl Error { pub fn go() -> u8 { 1 } }";
    let line = "use serde::Error;";
    for two in [
        format!("{line} {own} {methods}\n"),
        format!("{line} own! {{ {own} }} {methods}\n"),
        format!("own! {{ {line} }} {own} {methods}\n"),
        format!("own! {{ {line} {own} }} {methods}\n"),
        format!("use crate::deps::Error; {own} {methods}\n"),
        format!("own! {{ use crate::deps::Error; }} own! {{ {own} }} {methods}\n"),
        format!("fore::pass! {{ {line} {own} {methods} }}\n"),
    ] {
        let lines = [1, 3, 4].map(|line| format!("src/ask/mod.rs:{line} uses src/two/mod.rs"));
        let found = asked_beside_a_foreign_name(&two, ask);
        assert_eq!(found, json!({"src/two": lines}), "{two}");
    }
}

#[test]
fn an_own_tuple_beside_the_line_of_the_derive_of_its_name_is_a_value_too() {
    let ask = "pub fn run() -> u8 {\ncrate::two::Error(1).0 }\n";
    let two = "own! { use serde::Error; } #[derive(Error)] pub struct Error(pub u8);\n";
    let lines = ["src/ask/mod.rs:2 uses src/two/mod.rs"];
    let found = asked_beside_a_foreign_name(two, ask);
    assert_eq!(found, json!({"src/two": lines}));
}

#[test]
fn a_foreign_macro_named_as_its_crate_leaves_the_name_of_the_crate_to_the_crate() {
    let expected = json!({"src/one": ["src/ask/mod.rs:1 uses src/one/mod.rs"]});
    for ask in [
        "use crate::one::*;\nuse fore::{fore, json};\npub fn run() { fore!(); json!() }\n",
        "use crate::one::*;\nuse fore::json;\npub fn run() { fore!(); json!() }\n",
        "use crate::one::*;\npub fn run() {\nfore::lone(); }\n",
    ] {
        let twin = Twin {
            one: "[[pub use fore::fore;]]\n",
            two: "",
            ask,
        };
        for given in [in_code, in_texts] {
            assert_eq!(asked(&twin, given), expected, "{ask}");
        }
    }
}

#[test]
fn a_foreign_macro_stays_known_beside_an_own_module_of_its_name() {
    for (line, call) in [
        ("use fore::pass;", "pass!(1)"),
        ("use std::dbg;", "dbg!(1)"),
    ] {
        let name = call.split_once('!').expect("a macro is called").0;
        let two = format!(
            "{line} pub mod {name} {{ pub fn go() -> u8 {{ 1 }} }}\npub fn one() -> u8 {{ {call} }}\n"
        );
        let ask = format!(
            "use crate::two::{name}::*;\npub fn run() -> u8 {{\ngo() +\ncrate::two::{name}::go() }}\n"
        );
        let lines = [1, 4].map(|line| format!("src/ask/mod.rs:{line} uses src/two/mod.rs"));
        let found = asked_beside_a_foreign_name(&two, &ask);
        assert_eq!(found, json!({"src/two": lines}), "{two}");
    }
}

#[test]
fn an_own_item_under_another_condition_leaves_the_disallowed_one_of_its_name() {
    let banned_type = "std::time::Duration";
    let source = "[[#[cfg(feature = \"a\")] use std::time::Duration; \
                  #[cfg(feature = \"b\")] pub enum Duration { One }]]\n\
                  pub mod far { pub fn run(_: std::time::Duration) {} }\n";
    for given in [in_code, in_texts] {
        let source = given(source);
        let found = banned(&library(&source), &[banned_type]);
        assert_eq!(found.last(), Some(&format!("2 {banned_type}")), "{source}");
    }
}
