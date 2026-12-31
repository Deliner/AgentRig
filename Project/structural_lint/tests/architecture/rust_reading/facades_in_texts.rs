use super::project::{library, used};
use crate::structural_lint::tests::architecture::disallowed::banned;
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

const TWINS: [Twin; 15] = [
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
];

fn in_texts(source: &str) -> String {
    source.replace("[[", "fore::pass! { ").replace("]]", " }")
}

fn in_code(source: &str) -> String {
    source.replace("[[", "").replace("]]", "")
}

fn asked(twin: &Twin, written: fn(&str) -> String) -> Value {
    let Twin { one, two, ask } = twin;
    let [one, two, ask] = [one, two, ask].map(|source| written(source));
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
    for written in [in_code, in_texts] {
        assert_eq!(asked(&twin, written), json!({}));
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
        for written in [in_code, in_texts] {
            let source = written(&source);
            let found = banned(&library(&source), &[ID]);
            assert_eq!(found, [format!("4 {ID}")], "{source}");
        }
    }
}

#[test]
fn an_own_module_beside_a_wildcard_in_a_text_is_not_the_disallowed_one() {
    let source = "pub mod one { [[pub use std::*;]] pub mod process { pub fn id() -> u8 { 1 } } }\n\
                  pub mod ask { [[use crate::one::*;]] pub fn run() -> u8 { process::id() } }\n";
    let none: [String; 0] = [];
    for written in [in_code, in_texts] {
        assert_eq!(banned(&library(&written(source)), &[ID]), none);
    }
}
