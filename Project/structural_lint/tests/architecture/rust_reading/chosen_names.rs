use super::project::{compiled, used};
use crate::structural_lint::tests::architecture::rust_resolution::used_outside;
use serde_json::{Value, json};

const LIB: &str = "src/lib.rs";
const ASK: &str = "src/ask/mod.rs";
const AREA: &str = "src/area/mod.rs";
const FRONT: &str = "src/front/mod.rs";

fn lines(numbers: &[usize], file: &str) -> Value {
    let uses = numbers
        .iter()
        .map(|line| format!("{ASK}:{line} uses {file}"));
    json!(Vec::from_iter(uses))
}

fn asked<'f>(ask: &'f str, others: &[(&'f str, &'f str)]) -> Value {
    used(&[others, &[(ASK, ask)]].concat(), "src/ask")
}

struct Hiding {
    area: &'static str,
    words: &'static str,
    ask: &'static str,
    used: [(&'static str, &'static [usize], &'static str); 1],
}

const HIDING: [Hiding; 5] = [
    Hiding {
        area: "pub fn tools() {}",
        words: "pub(super) fn tools() {}",
        ask: "pub fn run() { crate::front::tools() }\n",
        used: [("src/front", &[1], FRONT)],
    },
    Hiding {
        area: "pub struct Error;",
        words: "pub(super) struct Error;",
        ask: "pub fn run(_: crate::front::Error) {}\n",
        used: [("src/front", &[1], FRONT)],
    },
    Hiding {
        area: "pub mod tools { pub mod deep { pub fn go() {} } }",
        words: "pub mod tools { pub fn other() {} }",
        ask: "use crate::front::tools::*;\npub fn run() { deep::go() }\n",
        used: [("src/area", &[1, 2], AREA)],
    },
    Hiding {
        area: "pub trait Make { fn make() {} }",
        words: "pub trait Make { fn other() {} }",
        ask: "use crate::front::Make;\npub fn run<T: Make>() {\nT::make() }\n",
        used: [("src/front", &[1, 3], FRONT)],
    },
    Hiding {
        area: "pub enum Kind { A }",
        words: "pub enum Kind { B }",
        ask: "pub fn run() -> crate::front::Kind {\ncrate::front::Kind::A }\n",
        used: [("src/front", &[1, 2], FRONT)],
    },
];

#[test]
fn a_facade_hands_on_the_item_of_a_module_and_not_the_one_it_hides() {
    for Hiding {
        area,
        words,
        ask,
        used,
    } in HIDING
    {
        let area = format!("pub mod words; pub use words::*; {area}\n");
        let words = format!("pub fn one() {{}} {words}\n");
        let used = json!(used.map(|(directory, numbers, file)| (directory, lines(numbers, file))));
        for library in ["front; pub mod area", "area; pub mod front"] {
            let library = format!("pub mod {library}; pub mod ask;\n");
            let others = [
                (LIB, library.as_str()),
                (FRONT, "pub use crate::area::*;\n"),
                (AREA, &area),
                ("src/area/words.rs", &words),
            ];
            let found = asked(ask, &others);
            let found = Vec::from_iter(found.as_object().unwrap());
            assert_eq!(json!(found), used, "{library}{ask}");
        }
    }
}

#[test]
fn a_name_that_a_line_gives_stays_its_own_beside_a_wildcard_with_a_namesake() {
    let ask = "use crate::hub::old::*;\npub fn run() { tools::go() }\n";
    let given = "pub use self::new as old;\n";
    let brought = "pub use crate::kit::*;\n";
    for hub in [[given, brought], [brought, given]] {
        let hub = hub.concat();
        let others = [
            (LIB, "pub mod hub; pub mod kit; pub mod ask;\n"),
            ("src/hub/mod.rs", hub.as_str()),
            ("src/kit/mod.rs", "pub mod new; pub mod old;\n"),
            ("src/kit/new.rs", "pub mod tools { pub fn go() {} }\n"),
            ("src/kit/old.rs", "pub fn low() {}\n"),
        ];
        let expected = json!({"src/kit": lines(&[1, 2], "src/kit/new.rs")});
        assert_eq!(asked(ask, &others), expected, "{hub}");
    }
}

#[test]
fn a_wildcard_gives_only_what_its_own_module_may_see() {
    let others = [
        (LIB, "pub mod area; pub mod front;\n"),
        (AREA, "mod word {} pub mod ask;\n"),
        (FRONT, "pub fn word() {} pub use crate::area::*;\n"),
        ("src/area/ask/mod.rs", "pub use crate::front::word;\n"),
    ];
    let expected = json!({"src/front": ["src/area/ask/mod.rs:1 uses src/front/mod.rs"]});
    let found = used_outside(&compiled(&others), "src/area/ask");
    assert_eq!(found, expected);
}

#[test]
fn a_closed_module_hides_its_namesake_behind_the_wildcard_beside_it() {
    let part = "pub(in crate) mod part { pub mod part { pub enum Kind { A } \
                impl Kind { pub const SIZE: usize = 1; } } }\n";
    let area = format!("{part}pub use crate::far::*;\n");
    let circle = "pub fn Kind() {}\npub use crate::area::part::*;\n";
    for (far, outer) in [
        (circle, "struct part {}"),
        (circle, "use self::word as part;"),
        ("pub struct part;\n", "struct part {}"),
    ] {
        let ask = format!(
            "pub struct word {{}} pub const fn run() -> usize {{ {outer} {{\n\
             use crate::front::part::part; {{\npart::Kind::SIZE }} }} }}\n"
        );
        let others = [
            (LIB, "pub mod far; pub mod front; pub mod area;\n"),
            ("src/far/mod.rs", far),
            (AREA, area.as_str()),
            (FRONT, "use crate::area::*;\npub mod ask;\n"),
            ("src/front/ask/mod.rs", ask.as_str()),
        ];
        let found = used_outside(&compiled(&others), "src/front/ask");
        let uses = [2, 3].map(|line| format!("src/front/ask/mod.rs:{line} uses {AREA}"));
        assert_eq!(found, json!({ "src/area": uses }), "{far}{outer}");
    }
}

#[test]
fn a_name_that_the_lines_of_several_builds_give_is_looked_for_behind_each_of_them() {
    let area = "#[cfg(one)] mod one;\n#[cfg(two)] mod two;\n\
                #[cfg(one)] use one as chosen;\n#[cfg(two)] use two as chosen;\n";
    for (owner, other) in [("one", "two"), ("two", "one")] {
        let here = format!("src/area/{owner}");
        let [entry, asking] = [format!("{here}/mod.rs"), format!("{here}/ask/mod.rs")];
        let bare = format!("src/area/{other}/mod.rs");
        let files = [
            (LIB, "pub mod area;\n"),
            (AREA, area),
            (entry.as_str(), "mod ask;\npub fn go() {}\n"),
            (bare.as_str(), "pub fn other() {}\n"),
            (
                asking.as_str(),
                "pub fn run() { crate::area::chosen::go(); }\n",
            ),
        ];
        let found = used_outside(&compiled(&files), &format!("{here}/ask"));
        let uses = [format!("{asking}:1 uses {entry}")];
        assert_eq!(found, json!({ here: uses }));
    }
}

#[test]
fn a_line_that_begins_with_its_own_name_takes_it_from_the_line_beside_it() {
    let ask = "use crate::far::kit;\npub fn run() {\nuse kit::word as kit;\n\
               use crate::front::kit;\nkit() }\n";
    let others = [
        (LIB, "pub mod far; pub mod front; pub mod ask;\n"),
        ("src/far/mod.rs", "pub mod kit;\n"),
        ("src/far/kit.rs", "pub mod word {}\n"),
        (FRONT, "pub mod kit;\n"),
        ("src/front/kit.rs", "pub fn word() {}\n"),
    ];
    let expected = json!({
        "src/far": lines(&[1], "src/far/kit.rs"),
        "src/front": lines(&[3, 4], "src/front/kit.rs"),
    });
    assert_eq!(asked(ask, &others), expected);
}

#[test]
fn a_name_that_two_lines_take_from_each_other_comes_from_the_wildcard_beside_them() {
    let others = [
        (
            LIB,
            "pub mod front; pub mod area; pub mod far; pub mod ask;\n",
        ),
        (FRONT, "pub use crate::area::Kind;\n"),
        (
            AREA,
            "pub use crate::far::*;\npub use crate::front::Kind;\n",
        ),
        ("src/far/mod.rs", "pub enum Kind { A }\n"),
        (
            ASK,
            "pub fn run() -> crate::front::Kind {\ncrate::front::Kind::A }\n",
        ),
    ];
    let found = used_outside(&compiled(&others), "src/ask");
    assert_eq!(found, json!({ "src/front": lines(&[1, 2], FRONT) }));
}

#[test]
fn a_facade_does_not_hand_on_the_variants_of_a_closed_enum() {
    let others = [
        (LIB, "pub mod hub; pub mod kit; pub mod top; pub mod ask;\n"),
        (
            "src/hub/mod.rs",
            "pub use self::Kind::*; enum Kind { item }\n",
        ),
        (
            "src/kit/mod.rs",
            "pub mod item { pub fn go() {} } pub use crate::hub::*;\n",
        ),
        ("src/top/mod.rs", "pub use crate::kit::item;\n"),
    ];
    let expected = json!({"src/kit": lines(&[1], "src/kit/mod.rs")});
    assert_eq!(asked("pub use crate::top::item;\n", &others), expected);
}

const TWO_KITS: [(&str, &str); 5] = [
    (LIB, "pub mod near; pub mod far; pub mod ask;\n"),
    ("src/near/mod.rs", "pub mod kit;\n"),
    ("src/near/kit.rs", "pub fn item() {}\n"),
    ("src/far/mod.rs", "pub mod kit;\n"),
    ("src/far/kit.rs", "pub mod item {}\n"),
];

#[test]
fn a_line_looks_for_its_item_only_in_the_module_that_another_line_names() {
    for (ask, line) in [
        (
            "use crate::far::*;\nuse crate::near::kit;\npub use kit::item;\n",
            3,
        ),
        (
            "use crate::far::kit;\npub fn run() {\nuse crate::near::kit;\nuse kit::item; }\n",
            4,
        ),
        (
            "use crate::far::kit;\npub fn run() {\nuse crate::near::kit; {\nuse kit::item as kit;\nkit() } }\n",
            4,
        ),
    ] {
        let found = asked(ask, &TWO_KITS);
        let from = |directory: &str| {
            let uses = found[directory].as_array().unwrap().iter();
            let here = format!("{ASK}:{line} ");
            let uses = uses.map(|used| used.as_str().unwrap());
            Vec::from_iter(uses.filter_map(|used| used.strip_prefix(&here).map(str::to_owned)))
        };
        assert_eq!(from("src/near"), ["uses src/near/kit.rs"], "{ask}");
        assert!(from("src/far").is_empty(), "{ask}{found}");
    }
}

const PARSER: &str = "src/parser/mod.rs";
const WORDS: &str = "pub struct Kind; impl Kind { pub fn go() -> u8 { 1 } }\n";

#[test]
fn a_name_that_the_lines_of_a_macro_body_take_from_a_crate_is_counted_in_that_body() {
    let ask = "pub fn run() -> u8 { told!() }\n";
    for (body, inner) in [
        ("use $crate::parser::words; use words::Kind; Kind::go()", ""),
        (
            "use $crate::parser::*; use words::Kind as Other; Other::go()",
            "",
        ),
        ("use $crate::parser::words::Kind; low!()", "Kind::go()"),
        (
            "use $crate::parser::words; low!()",
            "use words::Kind; Kind::go()",
        ),
        (
            "use $crate::parser::words; low!()",
            "use words::Kind; back!()",
        ),
    ] {
        let parser = format!("macro_rules! told {{ () => {{ {{ {body} }} }} }}\npub mod words;\n");
        let low = format!(
            "macro_rules! low {{ () => {{ {{ {inner} }} }} }}\n\
             macro_rules! back {{ () => {{ Kind::go() }} }}\n"
        );
        let others = [
            (
                LIB,
                "#[macro_use] pub mod low; #[macro_use] pub mod parser; pub mod ask;\n",
            ),
            ("src/low/mod.rs", low.as_str()),
            (PARSER, &parser),
            ("src/parser/words.rs", WORDS),
        ];
        let expected = json!({"src/parser": lines(&[1], PARSER)});
        assert_eq!(asked(ask, &others), expected, "{body} {inner}");
    }
}

#[test]
fn the_order_of_the_bounds_of_a_type_does_not_decide_which_trait_is_counted() {
    for bounds in ["Child + Parent", "Parent + Child"] {
        let others = [
            (LIB, "pub mod area; pub mod front; pub mod ask;\n"),
            (AREA, "pub trait Parent { fn make() {} }\n"),
            (FRONT, "pub trait Child: crate::area::Parent {}\n"),
        ];
        let imports = "use crate::area::Parent;\nuse crate::front::Child;\n";
        let expected = json!({
            "src/area": lines(&[1, 4], AREA),
            "src/front": lines(&[2], FRONT),
        });
        let ask = format!("{imports}pub fn run<T: {bounds}>() {{\nT::make() }}\n");
        assert_eq!(asked(&ask, &others), expected, "{bounds}");
        let ask = format!("{imports}pub trait Both: {bounds} {{ fn run() {{\nSelf::make() }} }}\n");
        assert_eq!(asked(&ask, &others), expected, "{bounds}");
    }
}

#[test]
fn a_named_foreign_module_wins_over_an_own_one_even_when_only_a_wildcard_opens_it() {
    for opening in [
        "use fore::tools;\nuse tools::*;",
        "use fore::{tools};\nuse tools::{*};",
        "use fore::tools as tools;\nuse self::tools::*;",
        "use fore::tools;\nfore::same! { use tools::*; }",
    ] {
        let top = format!("use crate::low::*;\n{opening}\npub fn run() {{ word(); go() }}\n");
        let files = [
            ("src/lib.rs", "pub mod low;\npub mod top;\n"),
            (
                "src/low/mod.rs",
                "pub mod tools;\nmod words;\npub use words::*;\n",
            ),
            ("src/low/words.rs", "pub fn word() {}\n"),
            ("src/low/tools.rs", "pub fn own() {}\n"),
            ("src/top/mod.rs", &top),
        ];
        let expected = json!({ "src/low": ["src/top/mod.rs:1 uses src/low/mod.rs"] });
        assert_eq!(used(&files, "src/top"), expected, "{opening}");
    }
}
