use super::namesakes::{outgoing, outgoing_of, used_outside};
use crate::structural_lint::tests::architecture::dependency_rules::measured;
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::{Consumer, Language};
use serde_json::json;

const GIVEN: [(&str, &str); 2] = [
    ("src/parser/mod.rs", "mod lexer;\npub use lexer::*;\n"),
    (
        "src/parser/lexer.rs",
        "pub fn token(size: u8) -> u8 { size }\npub fn other() -> u8 { 1 }\n\
         pub fn made<T: Default>() -> T { T::default() }\npub const LIMIT: u8 = 1;\n",
    ),
];
const GIVEN_BY_ENTRY: &str = "src/app/mod.rs:1 uses src/parser/mod.rs";
const CALLED_IN_ENTRY: &str = "src/app/mod.rs:3 uses src/parser/mod.rs";

fn checked(cases: &[(&str, &str)], called: Option<&str>) {
    for (declared, used) in cases {
        let app =
            format!("use crate::parser::*;\n{declared}\n{used} pub fn run() {{ other(); }}\n");
        let expected = [Some(GIVEN_BY_ENTRY), called].into_iter().flatten();
        let expected = json!({ "src/parser": Vec::from_iter(expected) });
        assert_eq!(outgoing(&app, &GIVEN), expected, "{app}");
    }
}

const BUILT_BY_NAME: &[(&str, &str)] = &[
    ("struct token(u8);", "fn one() -> u8 { self::token(1).0 }"),
    ("struct token;", "fn one() { let _ = self::token; }"),
    (
        "struct token(u8);",
        "fn one() -> u8 { vec![self::token(1)][0].0 }",
    ),
];
const NOT_BUILT_BY_NAME: &[(&str, &str)] = &[
    (
        "struct token { size: u8 }",
        "fn one() -> u8 { self::token(1) }",
    ),
    ("enum token {}", "fn one() -> u8 { self::token(1) }"),
    (
        "union token { size: u8 }",
        "fn one() -> u8 { self::token(1) }",
    ),
];

#[test]
fn a_struct_that_its_name_builds_stands_before_a_function_of_a_wildcard() {
    checked(BUILT_BY_NAME, None);
    checked(NOT_BUILT_BY_NAME, Some(CALLED_IN_ENTRY));
}

const SIZED: &str = "#[derive(Clone, Copy)] pub struct token { size: u8 }";
const GENERIC: &str = "pub struct token<T> { size: T } \
    impl<T: Default> token<T> { fn make() -> T { T::default() } }";
const GENERIC_MADE: &str = "struct made<T> { size: T }";

const TYPES: &[(&str, &str)] = &[
    (SIZED, "fn size(one: &self::token) -> u8 { one.size }"),
    (SIZED, "fn size() -> u8 { self::token { size: 1 }.size }"),
    (
        "enum token { One }",
        "mod inner { fn size(_: super::token) {} }",
    ),
    ("trait token {}", "impl self::token for u8 {}"),
    ("type token = u8;", "fn size() -> self::token { other() }"),
    (GENERIC, "fn size() -> u8 { self::token::<u8>::make() }"),
    (
        GENERIC,
        "fn size() -> u8 { self::token::<u8> { size: 1 }.size }",
    ),
];

#[test]
fn a_path_in_the_place_of_a_type_means_no_function() {
    checked(TYPES, None);
    checked(
        &[(GENERIC_MADE, "fn size() -> u8 { self::made::<u8>() }")],
        Some(CALLED_IN_ENTRY),
    );
}

const TYPES_IN_TEXT: &[(&str, &str)] = &[
    (
        SIZED,
        "fn size() -> u8 { vec![self::token { size: 1 }][0].size }",
    ),
    (
        SIZED,
        "fn size(one: token) -> bool { matches!(one, self::token { size: 1 }) }",
    ),
    (
        SIZED,
        "fn size() -> usize { vec![size_of::<self::token>()][0] }",
    ),
    (
        SIZED,
        "fn size(one: token) -> u8 { vec![{ let y: self::token = one; y.size }][0] }",
    ),
    (
        SIZED,
        "fn size() -> usize { vec![|one: &self::token| one.size].len() }",
    ),
    (
        SIZED,
        "fn size() -> usize { vec![Result::<u8, self::token>::Ok(1)].len() }",
    ),
    (
        SIZED,
        "fn size() -> usize { vec![None::<Result<self::token, u8>>].len() }",
    ),
    (
        SIZED,
        "fn size() -> usize { vec![None::<Result<u8, self::token>>].len() }",
    ),
    (
        SIZED,
        "fn size(one: token) -> u8 { vec![<self::token as Clone>::clone(&one)][0].size }",
    ),
    (
        SIZED,
        "fn size(one: token) -> u8 { vec![{ let y: self::token; y = one; y.size }][0] }",
    ),
    (
        SIZED,
        "fn size() -> usize { vec![None::<(fn() -> self::token, u8)>].len() }",
    ),
    (
        GENERIC,
        "fn size() -> u8 { vec![self::token::<u8>::make()][0] }",
    ),
    (
        GENERIC,
        "fn size() -> u8 { vec![self::token::<<u8 as ToOwned>::Owned>::make()][0] }",
    ),
    (
        GENERIC,
        "fn size() -> u8 { vec![self::token::<Vec<u8>> { size: Vec::new() }][0].size.len() as u8 }",
    ),
    (
        GENERIC,
        "fn size() -> usize { vec![None::<Box<self::token<u8>>>].len() }",
    ),
    (
        GENERIC,
        "fn size() -> usize { vec![|one: &self::token<u8>| one.size].len() }",
    ),
    (
        "type token = u8;",
        "fn size() -> u8 { vec![1 as self::token][0] }",
    ),
    (
        "type token = u8;",
        "fn size() -> usize { vec![|| -> self::token { 1 }].len() }",
    ),
    (
        "pub trait token {} impl token for u8 {}",
        "fn size() -> usize { vec![Box::new(1u8) as Box<dyn self::token + Send>].len() }",
    ),
    (
        "pub trait token {}",
        "macro_rules! made { ($t:ty) => { impl $crate::app::token for $t {} } } made!(u8);",
    ),
    (
        "pub trait token {}",
        "macro_rules! made { () => { impl<T: Copy> $crate::app::token for T {} } } made!();",
    ),
    (
        "pub trait token {} impl token for u8 {}",
        "fn size() -> u8 { vec![{ fn made(_: impl self::token) -> u8 { 1 } made(1u8) }][0] }",
    ),
    (
        SIZED,
        "macro_rules! made { () => { $crate::app::token { size: 1 } } } fn size() -> u8 { made!().size }",
    ),
];
const TYPE_BESIDE: &str = "pub struct LIMIT { size: u8 }";
const VALUES_IN_TEXT: &[(&str, &str)] = &[
    (
        TYPE_BESIDE,
        "fn size() -> bool { vec![1 < self::LIMIT][0] }",
    ),
    (
        TYPE_BESIDE,
        "fn size() -> bool { vec![self::LIMIT > 1][0] }",
    ),
    (TYPE_BESIDE, "fn size() -> u8 { vec![self::LIMIT >> 1][0] }"),
    (SIZED, "fn size() -> bool { vec![1 < self::token(1)][0] }"),
    (
        GENERIC_MADE,
        "fn size() -> u8 { vec![self::made::<u8>()][0] }",
    ),
    (
        "",
        "fn size() -> u8 { vec![if 1 == self::LIMIT { 1 } else { 2 }][0] }",
    ),
    ("", "fn size() -> bool { vec![1 < self::LIMIT][0] }"),
    ("", "fn size() -> bool { vec![self::LIMIT > 1][0] }"),
    ("", "fn size() -> u8 { vec![1 & self::LIMIT | 2][0] }"),
];

#[test]
fn signs_around_a_path_in_macro_text_tell_a_type() {
    checked(TYPES_IN_TEXT, None);
    checked(VALUES_IN_TEXT, Some(CALLED_IN_ENTRY));
}

#[test]
fn a_sign_of_a_type_in_macro_text_means_a_module_last() {
    let built = "($($name:ident)::+ { }) => { $($name)::+() }";
    let entered = "($($name:ident)::+ { }) => { $($name)::+::size() }";
    let both = "pub mod token;\nmod lexer;\npub use lexer::token;\n";
    let module = "pub mod token;\nmod lexer;\npub use lexer::other;\n";
    let functions = "pub fn token() -> u8 { 1 }\npub fn other() -> u8 { 2 }\n";
    for (rule, entry, file) in [(built, both, "mod"), (entered, module, "token")] {
        let directories = [
            ("src/parser/mod.rs", entry),
            ("src/parser/lexer.rs", functions),
            ("src/parser/token.rs", "pub fn size() -> u8 { 1 }\n"),
        ];
        let app = format!(
            "macro_rules! page {{ {rule} }}\npub fn run() -> u8 {{ page!(crate::parser::token {{ }}) }}\n"
        );
        let used = format!("src/app/mod.rs:2 uses src/parser/{file}.rs");
        assert_eq!(
            outgoing(&app, &directories),
            json!({ "src/parser": [used] }),
            "{app}"
        );
    }
}

const CLOSED_FIELDS: [&str; 5] = [
    "pub struct token(pub(in self) u8);\n",
    "pub struct token(u8);\nimpl token { pub fn size(&self) -> u8 { self.0 } }\n",
    "pub struct token(pub u8, u8);\nimpl token { pub fn size(&self) -> u8 { self.1 } }\n",
    "pub struct token(#[allow(unused)] pub(self) u8);\n",
    "pub struct token(pub u8, /* closed */ #[allow(unused)] u8);\n",
];
const OPEN_FIELDS: [&str; 4] = [
    "pub struct token(pub u8);\n",
    "pub struct token(#[allow(unused)] pub u8, /* open */ pub(crate) u8);\n",
    "pub struct token(pub(/* near */ crate) u8);\n",
    "pub struct token;\n",
];

#[test]
fn a_struct_with_a_closed_field_leaves_its_name_to_an_open_function() {
    let library = "pub mod app; pub mod lexer; pub mod words;\n";
    let app =
        "use crate::words::token;\nuse crate::lexer::*;\npub fn run() { let _ = self::token; }\n";
    let used = |words: &str| {
        let directory = [
            ("src/words.rs", words),
            ("src/lexer.rs", "pub fn token(size: u8) -> u8 { size }\n"),
        ];
        outgoing_of(library, app, &directory)
    };
    let expected = |third: &str| {
        json!({"src": [
            "src/app/mod.rs:1 uses src/words.rs",
            "src/app/mod.rs:2 uses src/lexer.rs",
            format!("src/app/mod.rs:3 uses {third}"),
        ]})
    };
    for words in CLOSED_FIELDS {
        assert_eq!(used(words), expected("src/lexer.rs"), "{words}");
    }
    for words in OPEN_FIELDS {
        assert_eq!(used(words), expected("src/words.rs"), "{words}");
    }
}

#[test]
fn a_closed_struct_leaves_its_name_to_an_open_function() {
    let library = "pub mod app; pub mod lexer; pub mod words;\n";
    let app = "use crate::words::*;\nuse crate::lexer::*;\n\
        pub fn run() { let _ = self::token; other(); }\n";
    for closed in ["struct token;", "struct token(pub u8);"] {
        let words = format!("{closed}\npub fn other() {{ let _ = token; }}\n");
        let directory = [
            ("src/words.rs", words.as_str()),
            ("src/lexer.rs", "pub fn token(size: u8) -> u8 { size }\n"),
        ];
        let used = json!({"src": [
            "src/app/mod.rs:1 uses src/words.rs",
            "src/app/mod.rs:2 uses src/lexer.rs",
            "src/app/mod.rs:3 uses src/lexer.rs",
        ]});
        assert_eq!(outgoing_of(library, app, &directory), used, "{closed}");
    }
}

#[test]
fn a_word_in_the_path_of_an_import_is_no_imported_name() {
    let library = "pub mod app; pub mod lexer; pub mod words;\n";
    let given = "pub mod parse { pub fn parse() -> u8 { 1 } pub fn load() -> u8 { 2 } }\n";
    let directory = [("src/words.rs", given), ("src/lexer.rs", given)];
    for (declared, used) in [
        (
            "",
            "use crate::words::parse::load; use crate::lexer::parse; load() + parse::load()",
        ),
        (
            "fn parse() {}",
            "use crate::words::parse::load; use crate::lexer::parse; load() + parse::load()",
        ),
        (
            "fn parse() {}",
            "use crate::words::parse as other; use crate::lexer::parse; other::load() + parse::load()",
        ),
    ] {
        let app = format!("{declared}\npub fn run() -> u8 {{ {used} }}\n");
        let used = ["words", "lexer"].map(|file| format!("src/app/mod.rs:2 uses src/{file}.rs"));
        assert_eq!(
            outgoing_of(library, &app, &directory),
            json!({ "src": used }),
            "{app}"
        );
    }
    let standard = "use std::str::Split;\nuse std::f64::consts::PI;\n\
        pub fn run(part: &str, _: Split<'_, char>) -> bool { str::is_empty(part) && f64::is_nan(PI) }\n\
        pub fn all() -> usize { use std::vec::IntoIter; let _: Option<IntoIter<u8>> = None; vec![1].len() }\n";
    assert_eq!(outgoing(standard, &GIVEN), json!({}));
}

#[test]
fn a_wildcard_may_bring_a_name_of_the_prelude() {
    let own = "pub struct Option;\nimpl Option { pub fn size() -> u8 { 1 } }\n";
    let app = "use crate::parser::*;\npub fn run() -> u8 { Option::size() }\n";
    let expected = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses src/parser/mod.rs"));
    let found = outgoing(app, &[("src/parser/mod.rs", own)]);
    assert_eq!(found, json!({ "src/parser": expected }));
}

#[test]
fn a_variant_that_a_wildcard_takes_from_an_enum_counts_on_its_entry() {
    let kind = "pub enum Kind { Word(u8), Number }\n";
    let here = format!("{kind}pub use Kind::*;\n");
    let beside = format!("{here}struct Word {{ size: u8 }}\n");
    let below = "mod kind;\npub use kind::Kind::{self, *};\n".to_owned();
    let file = [("src/parser/kind.rs", kind)];
    let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses src/parser/mod.rs"));
    for (entry, files) in [(here, &[][..]), (beside, &[]), (below, &file)] {
        let directory = [&[("src/parser/mod.rs", entry.as_str())], files].concat();
        for app in [
            "pub fn run() -> crate::parser::Kind {\ncrate::parser::Word(1) }\n",
            "use crate::parser::{Kind, Word};\npub fn run() -> crate::parser::Kind { Word(1) }\n",
        ] {
            let used = json!({ "src/parser": used });
            assert_eq!(outgoing(app, &directory), used, "{entry}{app}");
        }
    }
}

#[test]
fn a_line_of_a_block_starts_from_the_lines_of_that_block() {
    let library = "pub mod app;\npub mod parser;\npub mod lexer;\n";
    let app = "use crate::lexer as near;\nuse near::parse;\npub fn run() -> u8 {\n\
        use crate::parser as near;\nuse near::parse;\nparse::load() + parse() }\n";
    let entry = "pub mod parse;\npub use parse::parse;\n";
    let body = "pub fn parse() -> u8 { 1 }\npub fn load() -> u8 { 2 }\n";
    let files = [
        ("src/parser/mod.rs", entry),
        ("src/parser/parse.rs", body),
        ("src/lexer/mod.rs", entry),
        ("src/lexer/parse.rs", body),
    ];
    let used = json!({
        "src/lexer": [
            "src/app/mod.rs:1 uses src/lexer/mod.rs",
            "src/app/mod.rs:2 uses src/lexer/mod.rs",
            "src/app/mod.rs:2 uses src/lexer/parse.rs",
        ],
        "src/parser": [
            "src/app/mod.rs:4 uses src/parser/mod.rs",
            "src/app/mod.rs:5 uses src/parser/mod.rs",
            "src/app/mod.rs:5 uses src/parser/parse.rs",
            "src/app/mod.rs:6 uses src/parser/parse.rs",
        ],
    });
    assert_eq!(outgoing_of(library, app, &files), used);
}

#[test]
fn a_variant_is_known_behind_the_other_name_of_its_enum() {
    let library = "pub mod app;\npub mod kinds;\npub mod own;\n";
    let made = "macro_rules! made { ($name:ident, $one:ident) => { pub enum $name { $one } } }\n\
        made!(Other, Far);\n";
    let own = ("src/own/mod.rs", "pub use crate::kinds::Other::*;\n");
    let used = json!({"src/own": ["src/app/mod.rs:1 uses src/own/mod.rs"]});
    for kinds in [
        made,
        "pub enum Kind { Far, Near }\npub use self::Kind as Other;\n",
        "mod low { pub enum Kind { Far, Near } }\npub use low::Kind as Other;\n",
    ] {
        for app in [
            "pub fn run() { let _ = crate::own::Far; }\n",
            "use crate::own::Far;\npub fn run() { let _ = Far; }\n",
        ] {
            let modules = [own, ("src/kinds/mod.rs", kinds)];
            assert_eq!(outgoing_of(library, app, &modules), used, "{kinds}{app}");
        }
    }
}

const NAMED_AS_AN_EXTERNAL_FUNCTION: [&str; 5] = [
    "use crate::parser::swap;\npub fn run() -> u8 { use crate::own::*;\nswap::run() }\n",
    "use crate::parser::swap;\npub fn run() -> u8 { use crate::own::swap;\nswap::run() }\n",
    "use crate::parser::*;\npub fn run() -> u8 { use std::mem::swap;\nswap::run() }\n",
    "use crate::parser::*;\nuse std::mem::swap;\npub fn run() -> u8 { swap::run() }\n",
    "use crate::parser::swap;\npub fn run() -> u8 { #[cfg(not(unix))] use crate::own::far::swap; { #[cfg(not(unix))] use std::mem::swap;\nswap::run() } }\n",
];

const OWN: &str = "pub use std::mem::swap;\n\
                   pub mod far { pub mod swap { pub fn run() -> u8 { 2 } } }\n";

const BESIDE_AN_OWN: &str = "pub mod app;\npub mod own;\npub mod parser;\n";

#[test]
fn an_external_name_that_may_be_a_function_hides_no_module_of_its_name() {
    let directories = [
        ("src/own/mod.rs", OWN),
        ("src/parser/mod.rs", "pub mod swap;\n"),
        ("src/parser/swap.rs", "pub fn run() -> u8 { 1 }\n"),
    ];
    for app in NAMED_AS_AN_EXTERNAL_FUNCTION {
        let found = outgoing_of(BESIDE_AN_OWN, app, &directories);
        let found = found["src/parser"].as_array().unwrap();
        let used = json!("src/app/mod.rs:3 uses src/parser/swap.rs");
        assert_eq!(found.last(), Some(&used), "{app}");
    }
}

#[test]
fn an_external_module_is_not_sought_in_an_own_one_of_its_name_that_lacks_the_item() {
    let entry = "macro_rules! made { ($name:ident) => { pub struct $name; } }\nmade!(Held);\n";
    let app = "use crate::parser::*;\npub mod hash_map { use super::*;\npub fn run() -> Held {\n\
         use std::collections::hash_map;\nlet _ = hash_map::RandomState::new();\nHeld } }\n";
    let used = ["src/app/mod.rs:1 uses src/parser/mod.rs"];
    let found = outgoing(app, &[("src/parser/mod.rs", entry)]);
    assert_eq!(found, json!({ "src/parser": used }));
}

const PROVEN_TO_BE_A_MODULE: [&str; 3] = [
    "use crate::parser::*;\nuse std::sync::atomic;\npub fn run() {\ndrop(atomic::AtomicU8::new(1)); }\n",
    "use crate::parser::*;\npub fn run() { use std::sync::*;\n#[cfg(not(unix))] use std::sync::atomic;\ndrop(atomic::AtomicU8::new(1)); }\n",
    "use crate::parser::*;\npub fn run() { use std::sync::atomic; {\n#[cfg(not(unix))] use core::sync::atomic;\ndrop(atomic::AtomicU8::new(1)); } }\n",
];

const NEW_ATOMIC: &str = "std::sync::atomic::AtomicU8::new";

fn beside_an_own_atomic(app: &str) -> Consumer {
    let own = "pub struct AtomicU8;\nimpl AtomicU8 { pub fn new(_: u8) {} }\n";
    let files = [
        ("src/lib.rs", "pub mod app; pub mod parser;\n"),
        ("src/app/mod.rs", app),
        ("src/parser/mod.rs", "pub mod atomic;\n"),
        ("src/parser/atomic.rs", own),
    ];
    let consumer = measured(Language::Rust, "file-cycle", &files);
    consumer.external("rust: [std, core]");
    consumer.compiles("src/lib.rs", &[]);
    let found = banned(&consumer, &[NEW_ATOMIC]);
    assert_eq!(found, [format!("4 {NEW_ATOMIC}")], "{app}");
    consumer
}

// DECISION: D105
#[test]
fn an_external_name_that_a_ban_proves_a_module_hides_an_own_one() {
    for app in PROVEN_TO_BE_A_MODULE {
        let consumer = beside_an_own_atomic(app);
        let used = json!({ "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"] });
        assert_eq!(used_outside(&consumer, "src/app"), used, "{app}");
    }
}

// DECISION: D105
#[test]
fn a_wildcard_starts_from_each_module_that_a_condition_gives_the_name() {
    let app = "pub fn run() { #[cfg(not(unix))] use std::sync as words;\n\
               #[cfg(unix)] use crate::parser as words;\nuse words::*;\n\
               drop(atomic::AtomicU8::new(1)); }\n";
    let used = used_outside(&beside_an_own_atomic(app), "src/app");
    let last = json!("src/app/mod.rs:4 uses src/parser/atomic.rs");
    assert_eq!(used["src/parser"].as_array().unwrap().last(), Some(&last));
}

#[test]
fn a_module_of_the_standard_library_is_no_function() {
    let app = "use std::mem;\nuse crate::parser::*;\npub fn run() {\n\
               mem::swap(&mut 1, &mut 2); }\n";
    let directory = [
        ("src/parser/mod.rs", "pub mod mem;\n"),
        (
            "src/parser/mem.rs",
            "pub fn swap(_: &mut i32, _: &mut i32) {}\n",
        ),
    ];
    let used = json!({ "src/parser": ["src/app/mod.rs:2 uses src/parser/mod.rs"] });
    assert_eq!(outgoing(app, &directory), used);
}

#[test]
fn a_facade_that_gives_a_name_in_every_build_hides_a_farther_one() {
    let app = "use crate::parser::*;\npub fn run() -> u8 { use crate::own::*;\nswap::run() }\n";
    let own = "#[cfg(unix)] pub mod swap { pub fn run() -> u8 { 2 } }\n\
               #[cfg(not(unix))] pub use std::mem::*;\n";
    let directories = [
        ("src/own/mod.rs", own),
        ("src/parser/mod.rs", "pub mod swap;\n"),
        ("src/parser/swap.rs", "pub fn run() -> u8 { 1 }\n"),
    ];
    let found = outgoing_of(BESIDE_AN_OWN, app, &directories);
    let used = [2, 3].map(|line| format!("src/app/mod.rs:{line} uses src/own/mod.rs"));
    assert_eq!(found["src/own"], json!(used));
}
