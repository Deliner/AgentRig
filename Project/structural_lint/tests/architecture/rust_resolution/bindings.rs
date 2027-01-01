use super::namesakes::{outgoing, outgoing_of};
use crate::structural_lint::tests::architecture::{INCOMPLETE, declared, rust};
use serde_json::json;

fn owned(body: &str) -> String {
    format!(
        "pub struct Value; impl Value {{ fn value() -> i32 {{ crate::b::value() }} \
         fn call() -> i32 {{ {body} }} }} pub fn run() -> i32 {{ Value::call() }}"
    )
}

#[test]
fn self_binding_uses_its_lexical_owner() {
    let behavior = "pub trait Behavior { fn value() -> i32 { crate::b::value() } \
        fn call() -> i32 { Self::value() } } pub fn run() -> i32 { Value::call() } \
        pub struct Value; impl Behavior for Value {}";
    let owners = [
        owned("Self::value()"),
        owned("{ assert_eq!(Self::value(), 7); 7 }"),
        behavior.into(),
    ];
    for source in owners {
        let consumer = rust(&source);
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
        consumer.cycles();
    }
}

#[test]
fn prelude_names_preserve_local_bindings() {
    let standard =
        "pub fn run() -> i32 { let _ = String::new(); let _ = Vec::<u8>::new(); i32::from(7u8) }";
    let consumer = rust(standard);
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
    let consumer = rust("use crate::b as String; pub fn run() -> i32 { String::value() }");
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
    consumer.cycles();
    rust("use unknown::*; pub fn run() { String::value(); }").fails(INCOMPLETE);
}

const NAMED_INSIDE: [&str; 10] = [
    "pub fn run<D: Access>() -> i32 { D::value() }",
    "pub fn run<D: Access + Send>() -> i32 { D::value() }",
    "pub fn run<D: 'static + ?Sized + Default + Access>() -> i32 { D::value() }",
    "pub fn run<D>() -> i32 where D: Access { D::value() }",
    "pub fn run<D: Send + Iterator<Item = u8> + Default>(mut one: D) -> D { let _ = D::next(&mut one); D::default() }",
    "pub struct Kept<D>(pub D);\nimpl<D> Kept<D> { pub fn run() -> i32 where D: Access { D::value() } }",
    "pub fn run() -> i32 { struct Own; impl Own { fn value() -> i32 { 1 } } Own::value() }",
    "pub fn run() -> i32 { enum Own { One = 1 } Own::One as i32 }",
    "pub fn run<D: Access>() -> i32 { struct D; impl D { fn value() -> i32 { 1 } } D::value() }",
    "pub trait Made { type Kept; fn made(self) -> Self::Kept; }\n\
     impl Made for &Value { type Kept = i32; fn made(self) -> Self::Kept { Value::value() } }",
];

#[test]
fn a_name_that_a_function_or_its_bounds_declare_is_known() {
    for source in NAMED_INSIDE {
        for wildcard in ["", "use crate::b::*;\n"] {
            let consumer = rust(&format!(
                "use crate::b::{{Access, Value}};\n{wildcard}{source}\npub fn used() -> i32 {{ Value::value() }}\n"
            ));
            consumer.target(
                "pub trait Access { fn value() -> i32 { 7 } } pub struct Value; impl Access for Value {}",
            );
            consumer.compiles("src/lib.rs", &[]);
            consumer.passes();
        }
    }
}

#[test]
fn a_module_open_within_the_crate_is_open_to_its_other_modules() {
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/count.rs"]});
    for access in ["pub", "pub(crate)", "pub(super)"] {
        let entry = format!("{access} mod count;\n");
        let directory = [
            ("src/parser/mod.rs", entry.as_str()),
            ("src/parser/count.rs", "pub fn count() -> u8 { 1 }\n"),
        ];
        let app = "pub fn run() -> u8 { crate::parser::count::count() }\n";
        assert_eq!(outgoing(app, &directory), used, "{access}");
    }
}

const TOOLS_AND_KIND: &str = "pub mod tools { pub fn run() -> u8 { 1 } }\n\
    pub enum Kind {}\nimpl Kind { pub fn run() -> u8 { 2 } }\n";
const TIME: &str = "time::Duration::ZERO.subsec_nanos() as u8";
const OPENED_BY_SELF: [[&str; 4]; 4] = [
    ["lexer::tools", "tools::{self}", "tools::run()", "lexer.rs"],
    ["lexer::*", "tools::{self, run}", "tools::run()", "lexer.rs"],
    [
        "lexer::Kind",
        "Kind::{self as Open}",
        "Open::run()",
        "words.rs",
    ],
    ["std::time", "time::{self}", TIME, "words.rs"],
];

#[test]
fn an_import_of_self_is_as_open_as_the_module_it_names() {
    for [taken, opened, called, file] in OPENED_BY_SELF {
        let entry = format!("pub mod lexer; pub mod words;\nuse {taken};\n");
        let words = format!("pub use super::{opened};\n");
        let directory = [
            ("src/parser/mod.rs", entry.as_str()),
            ("src/parser/lexer.rs", TOOLS_AND_KIND),
            ("src/parser/words.rs", words.as_str()),
        ];
        let app = format!("pub fn run() -> u8 {{ crate::parser::words::{called} }}\n");
        let used = format!("src/app/mod.rs:1 uses src/parser/{file}");
        let used = json!({ "src/parser": [used] });
        assert_eq!(outgoing(&app, &directory), used, "{taken} {opened}");
    }
    let closed = "pub mod parser { mod tools { pub fn run() -> u8 { 1 } } pub use self::tools::{self as open}; } \
        pub fn run() -> u8 { self::parser::open::run() }";
    rust(closed).fails("unresolved Rust name self::parser::open::run");
}

const FACADE: &str = "mod facade { pub use std::*; pub use crate::parser::time; }\n\
    use facade::time::{self};\n";

#[test]
fn an_import_of_self_takes_only_the_module() {
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod words;\npub fn time() -> u8 { 0 }\n",
        ),
        ("src/parser/words.rs", "pub fn time() -> u8 { 1 }\n"),
    ];
    let (entry, words) = ("src/parser/mod.rs", "src/parser/words.rs");
    for (rest, used) in [
        (
            "pub fn run() -> u64 { time::Duration::ZERO.as_secs() }\n",
            vec![(1, entry)],
        ),
        (
            "use crate::parser::words::*;\n\
             pub fn run() -> time::Duration { time::Duration::from_secs(self::time().into()) }\n",
            vec![(1, entry), (3, words), (4, words)],
        ),
    ] {
        let used = used.iter();
        let used = used.map(|(line, file)| format!("src/app/mod.rs:{line} uses {file}"));
        let used = json!({"src/parser": Vec::from_iter(used)});
        assert_eq!(
            outgoing(&format!("{FACADE}{rest}"), &directory),
            used,
            "{rest}"
        );
    }
}

const MADE: &str = "macro_rules! made { () => { pub enum parse {} impl parse { pub fn id() -> u32 { 1 } } } }\n\
    made!();\npub fn parse() -> u32 { 3 }\n";

#[test]
fn a_name_that_is_only_supposed_counts_on_the_entry_that_opens_it() {
    for (lexer, words, called) in [
        (
            "pub use std::*;\npub fn time() -> u32 { 3 }\n",
            "time as parse",
            "parse::Duration::ZERO.subsec_nanos()",
        ),
        (MADE, "parse", "parse::id()"),
    ] {
        let words = format!("pub use super::lexer::{words};\n");
        let directory = [
            (
                "src/parser/mod.rs",
                "mod lexer; mod words;\npub use words::*;\n",
            ),
            ("src/parser/lexer.rs", lexer),
            ("src/parser/words.rs", words.as_str()),
        ];
        let app = format!("pub fn run() -> u32 {{ crate::parser::{called} }}\n");
        let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
        assert_eq!(outgoing(&app, &directory), used, "{called}");
    }
}

struct Beside {
    own: &'static str,
    file: &'static [(&'static str, &'static str)],
    words: &'static str,
    reader: &'static str,
    called: &'static str,
    uses: &'static [&'static str],
}

const BESIDE_A_CLOSED_IMPORT: [Beside; 3] = [
    Beside {
        own: "pub fn time() -> u8 { time::far() }\n",
        file: &[],
        words: "pub mod time { pub fn id() -> u8 { 1 } }\n",
        reader: "pub mod time { pub fn far() -> u8 { 2 } }\n",
        called: "time::id()",
        uses: &["1 uses src/parser/words.rs", "2 uses src/parser/words.rs"],
    },
    Beside {
        own: "pub mod time;\npub fn read() -> u8 { time() }\n",
        file: &[("src/parser/facade/time.rs", "")],
        words: "pub fn time() -> u8 { 1 }\n",
        reader: "pub fn time() -> u8 { 2 }\n",
        called: "time()",
        uses: &["1 uses src/parser/facade.rs"],
    },
    Beside {
        own: "pub fn time() -> u8 { time::far() }\n",
        file: &[],
        words: "pub use std::*;\n",
        reader: "pub mod time { pub fn far() -> u8 { 2 } }\n",
        called: "time::Duration::ZERO.subsec_nanos() as u8",
        uses: &["1 uses src/parser/facade.rs", "2 uses src/parser/facade.rs"],
    },
];

#[test]
fn an_import_by_name_goes_past_a_closed_import_to_what_a_wildcard_brings() {
    for beside in BESIDE_A_CLOSED_IMPORT {
        let Beside { own, called, .. } = beside;
        let facade = format!("pub use super::words::*;\nuse super::lexer::time;\n{own}");
        let entry = "pub mod facade;\nmod lexer; mod reader; mod words;\n";
        let directory = [
            ("src/parser/mod.rs", entry),
            ("src/parser/facade.rs", facade.as_str()),
            ("src/parser/lexer.rs", "pub use super::reader::time;\n"),
            ("src/parser/reader.rs", beside.reader),
            ("src/parser/words.rs", beside.words),
        ];
        let app = "use crate::parser::facade::time;\npub fn run() -> u8 { ".to_owned();
        let found = outgoing(
            &(app + called + " }\n"),
            &[&directory, beside.file].concat(),
        );
        let used = beside
            .uses
            .iter()
            .map(|used| format!("src/app/mod.rs:{used}"));
        assert_eq!(
            found,
            json!({ "src/parser": Vec::from_iter(used) }),
            "{own}"
        );
    }
}

const GIVEN_ON: &str = "pub use crate::parser::facade::time;\n";
const GIVEN_THROUGH_ALIASES: &str = "mod one { pub use super::two::facade; }\n\
    mod two { pub use crate::parser::facade; }\npub use self::one::facade::time;\n";
const GIVEN_AND_OPENED: &str = "mod again { pub use crate::parser::facade::time; }\nuse self::again::*;\n\
    use crate::parser::other::*;\npub fn run() -> u8 { time::id() }\n";
const TWICE_OPENED: &str = "use crate::parser::facade::*;\nuse crate::parser::other::*;\n";
const MODULE_IN_WORDS: &str = "pub mod time { pub fn id() -> u8 { 1 } }\n";
const TYPE_IN_WORDS: &str = "pub enum time {} impl time { pub fn id() -> u8 { 1 } }\n";
const FUNCTION_IN_WORDS: &str = "pub fn time() -> u8 { 1 }\n";
const TIME_OF_READER: &str = "use super::reader::time;\npub fn time() -> u8 { time::id() }\n";
const TIME_OF_LEXER: &str = "use super::lexer::time;\npub fn time() -> u8 { time::id() }\n";
const TIME_OF_STD: &str =
    "use std::time;\npub fn time() -> bool { time::Duration::ZERO.is_zero() }\n";
const ONLY_THE_MODULE_OF_STD: &str =
    "use std::time::{self};\npub fn time() -> bool { time::Duration::ZERO.is_zero() }\n";
const FUNCTION_OF_STD: &str =
    "use std::mem::drop as time;\npub fn end() { let last = time; last(1) }\n";
const MODULE_OF_STD: &str =
    "use std::time;\npub fn end() -> bool { time::Duration::ZERO.is_zero() }\n";
const BOTH_IN_WORDS: &str =
    "pub mod time { pub fn id() -> u8 { 1 } }\npub fn time() -> u8 { time::id() }\n";
const HIDDEN: [[&str; 4]; 9] = [
    [MODULE_OF_STD, BOTH_IN_WORDS, GIVEN_ON, "1 facade"],
    [TIME_OF_READER, MODULE_IN_WORDS, GIVEN_ON, "1 facade"],
    [TIME_OF_STD, MODULE_IN_WORDS, GIVEN_ON, "1 facade"],
    [
        ONLY_THE_MODULE_OF_STD,
        MODULE_IN_WORDS,
        GIVEN_ON,
        "1 facade",
    ],
    [
        TIME_OF_LEXER,
        "pub use super::far::time;\n",
        GIVEN_ON,
        "1 facade",
    ],
    [
        TIME_OF_LEXER,
        MODULE_IN_WORDS,
        GIVEN_THROUGH_ALIASES,
        "1 facade, 2 facade, 3 facade",
    ],
    [FUNCTION_OF_STD, MODULE_IN_WORDS, GIVEN_ON, "1 words"],
    [
        TIME_OF_LEXER,
        "pub use super::reader::time;\n",
        GIVEN_THROUGH_ALIASES,
        "1 facade, 2 facade, 3 facade",
    ],
    [
        TIME_OF_READER,
        TYPE_IN_WORDS,
        GIVEN_AND_OPENED,
        "1 facade, 3 other, 4 other",
    ],
];

fn beside_a_closed_import([facade, words, app]: [&str; 3]) -> String {
    let facade = format!("pub use super::words::*;\n{facade}");
    let entry =
        "pub mod facade; mod far; mod latest; mod lexer; pub mod other; mod reader; mod words;\n";
    let other = "pub mod time { pub fn id() -> u8 { 3 } }\npub fn time() -> u8 { 3 }\n";
    let directory = [
        ("src/parser/mod.rs", entry),
        ("src/parser/facade.rs", facade.as_str()),
        ("src/parser/far.rs", "pub use super::reader::time;\n"),
        ("src/parser/latest.rs", "pub use super::far::time;\n"),
        ("src/parser/lexer.rs", "pub use super::reader::time;\n"),
        ("src/parser/other.rs", other),
        (
            "src/parser/reader.rs",
            "pub mod time { pub fn id() -> u8 { 2 } }\n",
        ),
        ("src/parser/words.rs", words),
    ];
    let found = outgoing(app, &directory);
    let lines = found["src/parser"].as_array().into_iter().flatten();
    let lines = lines.filter_map(|line| line.as_str());
    let lines = lines.map(|line| {
        line.replace("src/app/mod.rs:", "")
            .replace("uses src/parser/", "")
            .replace(".rs", "")
    });
    Vec::from_iter(lines).join(", ")
}

#[test]
fn a_closed_import_known_no_later_than_a_wildcard_hides_what_the_wildcard_brings() {
    for [facade, words, app, used] in HIDDEN {
        assert_eq!(
            beside_a_closed_import([facade, words, app]),
            used,
            "{facade}{words}{app}"
        );
    }
}

#[test]
fn a_closed_import_from_a_module_below_hides_what_a_wildcard_brings() {
    let early = "pub use crate::parser::reader::*;\n";
    let late = "pub use crate::parser::latest::*;\n";
    let words = "pub use super::far::time;\n";
    let own = "use self::again::time;\npub fn time() -> u8 { time::id() }\n";
    for wildcards in [[early, late], [late, early]] {
        let facade = format!("mod again {{ {} }}\n{own}", wildcards.concat());
        assert_eq!(
            beside_a_closed_import([&facade, words, GIVEN_ON]),
            "1 facade",
            "{facade}"
        );
    }
}

#[test]
fn a_closed_import_hides_from_other_wildcards_only_what_it_may_bring() {
    let function = "use std::mem::drop as time;\npub fn end() { time(1) }\n";
    let macro_of_std = "use std::format as time;\npub fn end() -> String { time!(\"end\") }\n";
    let path = "pub fn run() -> u8 { time::id() }\n";
    let call = "pub fn run() -> u8 { self::time() }\n";
    for (facade, words, used) in [
        (TIME_OF_LEXER, MODULE_IN_WORDS, path),
        (MODULE_OF_STD, MODULE_IN_WORDS, path),
        (function, FUNCTION_IN_WORDS, call),
    ] {
        let app = format!("{TWICE_OPENED}{used}");
        assert_eq!(
            beside_a_closed_import([facade, words, &app]),
            "1 facade, 2 other, 3 other",
            "{facade}"
        );
    }
    for (facade, words, used, expected) in [
        (MODULE_OF_STD, FUNCTION_IN_WORDS, call, "1 facade, 2 facade"),
        (function, MODULE_IN_WORDS, path, "1 facade, 2 words"),
        (macro_of_std, MODULE_IN_WORDS, path, "1 facade, 2 words"),
    ] {
        let app = format!("use crate::parser::facade::*;\n{used}");
        assert_eq!(
            beside_a_closed_import([facade, words, &app]),
            expected,
            "{facade}"
        );
    }
}

#[test]
fn a_closed_import_closes_a_module_that_its_own_file_may_see() {
    let library = "mod tools { pub fn run() -> u8 { 2 } }\n\
        pub mod app; pub mod facade; mod lexer; mod words;\n";
    let directory = [
        (
            "src/facade.rs",
            "pub use super::words::*;\npub use super::lexer::*;\n",
        ),
        (
            "src/lexer.rs",
            "pub mod tools { pub fn run() -> u8 { 1 } }\n",
        ),
        (
            "src/words.rs",
            "use super::tools;\npub fn other() -> u8 { tools::run() }\n",
        ),
    ];
    let app = "pub fn run() -> u8 { crate::facade::tools::run() }\n";
    let used = json!({"src": ["src/app/mod.rs:1 uses src/lexer.rs"]});
    assert_eq!(outgoing_of(library, app, &directory), used);
}

#[test]
fn a_module_that_a_closed_wildcard_brings_first_stays_closed() {
    let entry = "mod far; mod inner; mod latest; mod lexer; mod reader; mod words;\n\
        mod one { pub(super) use super::two::source; }\nmod two { pub(super) use super::words as source; }\n\
        use lexer::*;\npub fn time() -> u8 { time::id() }\n";
    let app = "pub use crate::parser::time;\npub fn run() -> u8 { self::time() }\n";
    let used = ["1", "2"].map(|line| format!("src/app/mod.rs:{line} uses src/parser/mod.rs"));
    let late = "pub use super::latest::*;\nuse super::reader::*;\n";
    for (words, way) in [
        ("use super::reader::*;\npub use super::inner::*;\n", "words"),
        (late, "words"),
        (late, "one::source"),
    ] {
        let entry = format!("{entry}pub use self::{way}::*;\n");
        let directory = [
            ("src/parser/mod.rs", entry.as_str()),
            ("src/parser/far.rs", "pub use super::inner::time;\n"),
            (
                "src/parser/inner.rs",
                "pub mod time { pub fn id() -> u8 { 1 } }\n",
            ),
            ("src/parser/latest.rs", "pub use super::far::time;\n"),
            ("src/parser/lexer.rs", "pub use super::inner::time;\n"),
            (
                "src/parser/reader.rs",
                "pub mod time { pub fn id() -> u8 { 2 } }\n",
            ),
            ("src/parser/words.rs", words),
        ];
        let found = outgoing(app, &directory);
        assert_eq!(found, json!({"src/parser": used}), "{words}{way}");
    }
}

#[test]
fn imports_without_a_name_are_no_namesakes() {
    let consumer = rust("use std::fmt::Write as _; use std::io::Read as _; pub fn run() {}");
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
}

#[test]
fn a_primitive_keeps_its_items_beside_a_module_of_its_name() {
    let source = "pub mod bool { pub fn run() -> i32 { crate::b::value() } }\n\
                  pub trait Named { const NAME: i32; }\n\
                  impl Named for bool { const NAME: i32 = 1; }\n\
                  pub fn run() -> i32 { assert_eq!(bool::NAME, 1); bool::NAME + bool::run() }\n";
    let consumer = rust(source);
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
    consumer.cycles();
}

#[test]
fn a_name_that_macro_text_imports_is_known_in_it() {
    for (line, known) in [
        ("use std::time::Instant;", true),
        ("use std::{time::Instant, mem};", true),
        ("use std::time::SystemTime as Instant;", true),
        ("use std::time::Instant as Moment;", false),
    ] {
        let source = format!("pub fn run() {{ custom::either! {{ {line} Instant::now() }} }}");
        let consumer = declared("[std, custom]", &source);
        match known {
            true => consumer.passes(),
            false => consumer.fails("unresolved Rust name Instant::now"),
        }
    }
}

#[test]
fn an_absent_name_in_a_macro_that_nothing_calls_is_told() {
    let body = "#[macro_export] macro_rules! noted { ($text:expr) => { $crate::Level::Warn } }";
    rust(body).rejects("unresolved Rust name crate::Level::Warn");
}
