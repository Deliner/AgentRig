use super::crates::peer;
use super::namesakes::{outgoing, used_outside};
use crate::structural_lint::tests::architecture::{INCOMPLETE, messages, rust};
use serde_json::json;

#[test]
fn an_external_name_behind_a_wildcard_does_not_hide_a_module_of_its_own() {
    let directory = [
        (
            "src/parser/mod.rs",
            "mod prelude;\npub mod io;\npub use prelude::*;\n",
        ),
        ("src/parser/prelude.rs", "pub use std::io;\n"),
        ("src/parser/io.rs", "pub fn run() -> u8 { 1 }\n"),
    ];
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/io.rs"]});
    assert_eq!(outgoing("pub use crate::parser::io;\n", &directory), used);
}

#[test]
fn wildcards_over_modules_that_a_later_wildcard_brings_are_followed() {
    let names = Vec::from_fn(12, |index| format!("part{index}"));
    let entry = names.iter().map(|name| format!("pub mod {name};\n"));
    let entry = String::from_iter(entry);
    let parts = names.iter().map(|name| {
        let path = format!("src/parser/{name}.rs");
        let deep = format!("pub mod {name}_deep {{ pub fn run() -> u8 {{ 1 }} }}");
        let text = format!("pub mod {name}_inner {{ {deep} }}\n");
        (path, text)
    });
    let parts = Vec::from_iter(parts);
    let mut directory = vec![("src/parser/mod.rs", entry.as_str())];
    directory.extend(
        parts
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    let globs = names.iter().map(|name| format!("use {name}::*; "));
    let app = format!(
        "use std::collections::*; use part11_inner::*; {}use crate::parser::*;\n\
         pub fn run() -> u8 {{ part11_deep::run() }}\n",
        String::from_iter(globs)
    );
    let found = outgoing(&app, &directory);
    let used = found["src/parser"].as_array().unwrap();
    let last = json!("src/app/mod.rs:2 uses src/parser/part11.rs");
    assert_eq!(used.last(), Some(&last), "{used:?}");
    assert_eq!(used.len(), names.len() + 2, "{used:?}");
}

#[test]
fn a_wildcard_brings_what_the_asking_code_can_see_through_it() {
    let closed = "mod tools { pub fn own() -> i32 { 1 } }";
    for (inner, called) in [
        ("use crate::prelude::*; use super::*;", "own"),
        ("use crate::prelude::*;", "value"),
    ] {
        let consumer = rust(&format!(
            "{closed} pub mod inner {{ {inner} pub fn run() -> i32 {{ tools::{called}() }} }}"
        ));
        let library = match called {
            "own" => "pub mod prelude { pub use crate::a::*; }",
            _ => "pub mod prelude { pub use crate::a::*; pub use crate::b::*; }",
        };
        consumer.target("pub mod tools { pub fn value() -> i32 { 7 } }\n");
        consumer.write("src/lib.rs", &format!("pub mod a; pub mod b; {library}\n"));
        consumer.compiles("src/lib.rs", &[]);
        let found = consumer.lint();
        let found = messages(&found);
        let complete = found.iter().all(|message| !message.contains(INCOMPLETE));
        assert!(complete, "{inner} {found:?}");
    }
}

#[test]
fn a_standard_macro_beside_a_wildcard_stays_external() {
    for wildcard in ["use super::*;", "use crate::b::*;"] {
        let consumer = rust(&format!(
            "pub fn format() -> i32 {{ 7 }} \
             pub mod inner {{ {wildcard} pub fn run() -> String {{ format!(\"{{}}\", 7) }} }}"
        ));
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
    }
}

#[test]
fn a_wildcard_over_a_generated_module_is_followed_to_the_generated_code() {
    let consumer = rust(
        "include!(concat!(env!(\"OUT_DIR\"), \"/parts.rs\")); use words::*; use lexer::*; \
         pub fn run() -> i32 { crate::b::value() }",
    );
    consumer.passes();
    consumer.cycles();
    let consumer = rust(
        "pub mod made { include!(concat!(env!(\"OUT_DIR\"), \"/parts.rs\")); } use made::*; \
         pub fn run() -> i32 { parts::value() + crate::b::value() }",
    );
    consumer.passes();
    consumer.cycles();
}

#[test]
fn a_name_that_two_external_wildcards_may_bring_stays_unknown() {
    let consumer = rust(
        "use std::collections::*; use std::fmt::*; \
         pub fn run() -> usize { HashMap::<u8, u8>::new().len() }",
    );
    consumer.compiles("src/lib.rs", &[]);
    consumer.rejects("unresolved Rust name HashMap::new");
}

#[test]
fn a_standard_name_stays_external_behind_two_external_wildcards() {
    let platforms = "#[cfg(not(windows))] pub use core::*; #[cfg(windows)] pub use std::*;";
    let two = "pub use std::collections::*; pub use std::vec::*; pub use std::string::*;";
    let itself = format!("{two} pub fn made() -> Vec<u8> {{ self::Vec::new() }}");
    for (prelude, app) in [
        (
            platforms,
            "use prelude::str; pub fn run() -> bool { str::from_utf8(&[1]).is_ok() }",
        ),
        (
            platforms,
            "pub fn run() -> bool { prelude::str::from_utf8(&[1]).is_ok() }",
        ),
        (
            two,
            "use prelude::{String, Vec}; \
             pub fn run() -> (String, Vec<u8>) { (String::new(), Vec::new()) }",
        ),
        (
            two,
            "pub fn run() -> prelude::String { prelude::String::new() }",
        ),
        (&itself, "pub fn run() -> usize { prelude::made().len() }"),
    ] {
        let consumer = rust(&format!("pub mod prelude {{ {prelude} }} {app}"));
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
    }
}

#[test]
fn a_circle_of_imports_keeps_an_external_module_beside_the_function_of_its_name() {
    let consumer = rust(
        "pub mod facade { pub use super::words::time; } \
         pub mod reader { pub use super::facade::time; } \
         pub mod words { pub fn time() -> u32 { 1 } \
         pub use super::reader::*; pub use std::*; } \
         pub fn run() -> u32 { facade::time() + facade::time::Duration::ZERO.subsec_nanos() }",
    );
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
}

#[test]
fn an_imported_function_does_not_hide_an_external_module_behind_a_wildcard() {
    let zero = "pub fn time() -> std::time::Duration { std::time::Duration::ZERO }\n";
    let app = "use std::*;\nuse crate::parser::time;\n\
        pub fn run() -> time::Duration { time() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:2 uses src/parser/mod.rs"]});
    assert_eq!(outgoing(app, &[("src/parser/mod.rs", zero)]), used);
}

#[test]
fn a_closed_import_of_a_function_does_not_hide_an_external_module_behind_a_wildcard() {
    let consumer = rust(
        "pub mod lexer { pub fn time() {} } \
         pub mod words { pub use std::*; } \
         pub mod facade { use super::lexer::time; pub use super::words::*; pub fn used() { time() } } \
         pub fn run() -> u32 { facade::time::Duration::ZERO.subsec_nanos() }",
    );
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
}

#[test]
fn an_open_import_of_a_function_brings_the_external_module_of_its_name() {
    let directory = [
        ("src/parser/mod.rs", "pub mod facade;\npub mod words;\n"),
        (
            "src/parser/facade.rs",
            "pub use std::*;\npub fn time() -> time::Duration { time::Duration::ZERO }\n",
        ),
        (
            "src/parser/words.rs",
            "use super::facade::time;\npub fn other() -> std::time::Duration { time() }\n",
        ),
    ];
    let open = "use crate::parser::facade::time;\npub fn run() -> time::Duration { time() }\n";
    let used = json!({"src/parser": [
        "src/app/mod.rs:1 uses src/parser/facade.rs",
        "src/app/mod.rs:2 uses src/parser/facade.rs",
    ]});
    assert_eq!(outgoing(open, &directory), used);
    let closed = "use crate::parser::words::*;\nuse std::*;\n\
        pub fn run() -> u64 { time::Duration::ZERO.as_secs() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/words.rs"]});
    assert_eq!(outgoing(closed, &directory), used);
}

#[test]
fn a_named_import_goes_before_a_module_behind_a_wildcard() {
    let directory = [
        ("src/parser/mod.rs", "pub mod facade;\npub mod words;\n"),
        ("src/parser/facade.rs", "pub use std::*;\n"),
        (
            "src/parser/words.rs",
            "pub mod time { pub fn run() -> u8 { 1 } }\n",
        ),
    ];
    let app = "use crate::parser::facade::time;\nuse crate::parser::words::*;\n\
        pub fn run() -> u64 { time::Duration::ZERO.as_secs() }\n";
    let used = json!({"src/parser": [
        "src/app/mod.rs:1 uses src/parser/facade.rs",
        "src/app/mod.rs:2 uses src/parser/words.rs",
        "src/app/mod.rs:3 uses src/parser/facade.rs",
    ]});
    assert_eq!(outgoing(app, &directory), used);
}

#[test]
fn a_closed_name_hides_what_its_own_file_takes_by_a_wildcard() {
    for closed in [
        "fn tools() -> u8 { 3 }",
        "use super::reader::tools;",
        "use super::reader::id as tools;",
    ] {
        let words = format!("pub use super::reader::*;\n{closed}\npub fn other() {{ tools(); }}\n");
        let directory = [
            (
                "src/parser/mod.rs",
                "pub mod lexer;\nmod reader;\npub mod words;\n",
            ),
            ("src/parser/lexer.rs", "pub fn tools() -> u8 { 1 }\n"),
            (
                "src/parser/reader.rs",
                "pub use std::process::id;\npub fn tools() -> u8 { 2 }\n",
            ),
            ("src/parser/words.rs", &words),
        ];
        let app = "use crate::parser::words::*;\nuse crate::parser::lexer::*;\n\
            pub fn run() -> u8 { self::tools() }\n";
        let used = json!({"src/parser": [
            "src/app/mod.rs:1 uses src/parser/words.rs",
            "src/app/mod.rs:2 uses src/parser/lexer.rs",
            "src/app/mod.rs:3 uses src/parser/lexer.rs",
        ]});
        assert_eq!(outgoing(app, &directory), used, "{closed}");
    }
}

const CARRIED: &str = "pub mod prelude { pub use super::parse; }\n";
const CLOSED_BESIDE_A_FUNCTION: [&str; 4] = [
    "mod parse { pub fn parse() -> u8 { 1 } }\npub use parse::parse;\n",
    "enum parse {}\npub fn parse() -> u8 { 1 }\n",
    "use super::reader::parse;\npub fn parse() -> u8 { 1 }\n",
    "mod inner { use super::super::reader::*; pub fn parse() -> u8 { 1 } \
     pub mod deep { pub use super::parse; } }\npub use inner::deep::parse;\n",
];

#[test]
fn an_open_import_does_not_open_a_closed_module_of_the_same_name() {
    for closed in CLOSED_BESIDE_A_FUNCTION {
        let words = format!("{closed}{CARRIED}");
        let directory = [
            (
                "src/parser/mod.rs",
                "pub mod facade; mod lexer; mod reader; mod words;\n",
            ),
            (
                "src/parser/facade.rs",
                "pub use super::words::prelude::*;\npub use super::lexer::*;\n",
            ),
            (
                "src/parser/lexer.rs",
                "pub mod parse { pub fn run() -> u8 { 2 } }\n",
            ),
            (
                "src/parser/reader.rs",
                "pub mod parse { pub fn inner() -> u8 { 3 } }\n",
            ),
            ("src/parser/words.rs", &words),
        ];
        let app = "pub fn run() -> u8 { crate::parser::facade::parse::run() }\n";
        let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/lexer.rs"]});
        assert_eq!(outgoing(app, &directory), used, "{closed}");
    }
}

#[test]
fn a_closed_name_of_an_external_module_does_not_close_what_is_taken_through_it() {
    let entry = "use std::io as inner;\npub use self::inner::Error;\n";
    let app = "pub fn run() -> Option<crate::parser::Error> { None }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    assert_eq!(outgoing(app, &[("src/parser/mod.rs", entry)]), used);
}

#[test]
fn a_closed_wildcard_does_not_close_what_an_open_one_brings_too() {
    let entry = |first, second| {
        format!(
            "mod facade; mod lexer; mod words;\n{first}\n{second}\npub use words::parse as read;\n"
        )
    };
    let (closed, open) = ("use lexer::*;", "pub use facade::*;");
    for entry in [entry(closed, open), entry(open, closed)] {
        for (lexer, called, file) in [
            ("pub fn parse() -> u8 { 1 }\n", "read()", "mod.rs"),
            (MODULE, "read::run()", "lexer.rs"),
        ] {
            let directory = [
                ("src/parser/mod.rs", entry.as_str()),
                ("src/parser/facade.rs", "pub use super::lexer::*;\n"),
                ("src/parser/lexer.rs", lexer),
                ("src/parser/words.rs", "pub use super::parse;\n"),
            ];
            let app = format!("pub fn run() -> u8 {{ crate::parser::{called} }}\n");
            let used = json!({"src/parser": [format!("src/app/mod.rs:1 uses src/parser/{file}")]});
            assert_eq!(outgoing(&app, &directory), used, "{entry}{lexer}");
        }
    }
}

#[test]
fn a_closed_import_of_an_external_name_does_not_hide_an_open_one_behind_a_wildcard() {
    for (import, lexer, called, file) in [
        (
            "use std::format as parse; pub fn other() -> String { parse!(\"one\") }",
            "pub fn parse() -> u8 { 1 }\n",
            "parse()",
            "mod.rs",
        ),
        (
            "use std::mem::drop as parse; pub fn other() { parse(1) }",
            MODULE,
            "parse::run()",
            "lexer.rs",
        ),
    ] {
        let entry = format!("mod lexer;\n{import}\npub use lexer::*;\n");
        let directory = [
            ("src/parser/mod.rs", entry.as_str()),
            ("src/parser/lexer.rs", lexer),
        ];
        let app = format!("pub fn run() -> u8 {{ crate::parser::{called} }}\n");
        let used = json!({"src/parser": [format!("src/app/mod.rs:1 uses src/parser/{file}")]});
        assert_eq!(outgoing(&app, &directory), used, "{import}");
    }
}

#[test]
fn a_macro_behind_a_closed_import_of_an_external_name_is_not_taken_for_its_maker() {
    let made = |name: &str| {
        let rule = "macro_rules! made { ($name:ident) => { pub struct $name; impl $name { pub fn run() -> u8 { 1 } } } }";
        format!("{rule} made!({name});\n")
    };
    let [reader, words] = ["read", "parse"].map(made);
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod lexer;\nmod reader;\npub mod words;\n",
        ),
        (
            "src/parser/lexer.rs",
            "use std::mem::drop as parse;\npub use super::reader::*;\npub fn other() { parse(1) }\n",
        ),
        ("src/parser/reader.rs", reader.as_str()),
        ("src/parser/words.rs", words.as_str()),
    ];
    let app = "use crate::parser::lexer::*;\nuse crate::parser::words::*;\npub fn run() -> u8 { parse::run() }\n";
    let used = json!({"src/parser": [
        "src/app/mod.rs:1 uses src/parser/lexer.rs",
        "src/app/mod.rs:2 uses src/parser/words.rs",
        "src/app/mod.rs:3 uses src/parser/words.rs",
    ]});
    assert_eq!(outgoing(app, &directory), used);
}

const TYPE: &str = "pub enum parse {} impl parse { pub fn run() -> u8 { 3 } }\n";
const MODULE: &str = "pub mod parse { pub fn run() -> u8 { 2 } }\n";
const CALLED: &str = "pub fn run() -> u8 { crate::parser::facade::parse::run() }\n";
const CALLED_HERE: &str = "pub mod facade { pub use crate::parser::facade::*; }\n\
    pub mod both { pub use super::facade::*; pub use crate::parser::reader::*; }\n\
    pub fn run() -> u8 { both::parse::run() }\n";
const DISPUTED: &str = "use super::reader::*;\npub use super::lexer::*;\n";
const DISPUTED_BACKWARD: &str = "pub use super::lexer::*;\nuse super::reader::*;\n";
const TAKEN_TWICE: &str = "use super::lexer::*;\npub use super::lexer::*;\n";
const TAKEN_AROUND: &str =
    "use super::lexer::*;\nuse super::reader::*;\npub use super::lexer::*;\n";
const BESIDE_A_TYPE: &str = "pub use super::words::*;\npub use super::reader::*;\n";
const TAKEN_AGAIN: &str = "pub use super::words::*;\nuse super::lexer::*;\n";
const BESIDE_A_DISPUTE: &str = "pub use super::reader::*;\nuse super::words::*;\n";
const BESIDE_A_DISPUTE_BACKWARD: &str = "use super::words::*;\npub use super::reader::*;\n";
const DISPUTES: [([&str; 4], &[&str]); 7] = [
    ([CALLED, "", BESIDE_A_DISPUTE, DISPUTED], &["facade.rs"]),
    (
        [CALLED, "", BESIDE_A_DISPUTE_BACKWARD, DISPUTED],
        &["facade.rs"],
    ),
    ([CALLED, "", BESIDE_A_TYPE, DISPUTED], &["facade.rs"]),
    ([CALLED, "", TAKEN_AGAIN, DISPUTED_BACKWARD], &["lexer.rs"]),
    ([CALLED, "", TAKEN_AGAIN, TAKEN_AROUND], &["lexer.rs"]),
    (
        [CALLED, "", "pub use super::words::*;\n", TAKEN_TWICE],
        &["lexer.rs"],
    ),
    (
        [
            CALLED_HERE,
            "mod parse { pub fn inner() -> u8 { 1 } }\n",
            "pub use super::*;\npub use super::lexer::*;\n",
            DISPUTED,
        ],
        &["facade.rs", "reader.rs", "reader.rs"],
    ),
];

#[test]
fn a_name_that_two_wildcards_dispute_is_taken_from_elsewhere() {
    for ([app, around, facade, words], files) in DISPUTES {
        let entry = format!("pub mod facade; mod lexer; pub mod reader; mod words;\n{around}");
        let lines = (1..).zip(files);
        let used =
            lines.map(|(line, file)| format!("src/app/mod.rs:{line} uses src/parser/{file}"));
        let directory = [
            ("src/parser/mod.rs", entry.as_str()),
            ("src/parser/facade.rs", facade),
            ("src/parser/lexer.rs", MODULE),
            ("src/parser/reader.rs", TYPE),
            ("src/parser/words.rs", words),
        ];
        let used = json!({ "src/parser": Vec::from_iter(used) });
        assert_eq!(outgoing(app, &directory), used, "{facade}{words}");
    }
}

#[test]
fn an_external_wildcard_reached_twice_is_one_source() {
    for words in ["pub use super::facade::*;", "pub use std::collections::*;"] {
        let consumer = rust(&format!(
            "pub mod facade {{ pub use super::words::*; pub use std::collections::*; }} \
             pub mod words {{ {words} }} \
             pub fn run() -> usize {{ facade::HashMap::<u8, u8>::new().len() }}"
        ));
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
    }
}

#[test]
fn an_import_from_the_module_that_opens_its_file_is_no_cycle() {
    let consumer = rust(
        "pub mod facade { pub use words::*; use std::collections::*; \
         mod words { use super::HashMap; \
         pub fn count() -> usize { HashMap::<u8, u8>::new().len() } } } \
         pub fn run() -> usize { facade::count() }",
    );
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
}

#[test]
fn a_function_from_a_file_with_generated_code_does_not_hide_a_module_behind_a_wildcard() {
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod facade;\nmod lexer;\nmod util;\n",
        ),
        (
            "src/parser/facade.rs",
            "pub use super::util::tools;\npub use super::lexer::*;\n",
        ),
        (
            "src/parser/lexer.rs",
            "pub mod tools { pub fn run() -> u8 { 1 } }\n",
        ),
        (
            "src/parser/util.rs",
            "thread_local! { static LEVEL: u8 = const { 1 }; }\n\
             pub fn tools() -> u8 { LEVEL.with(|level| *level) }\n",
        ),
    ];
    let app = "pub fn run() -> u8 { crate::parser::facade::tools::run() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/lexer.rs"]});
    assert_eq!(outgoing(app, &directory), used);
}

#[test]
fn a_wildcard_of_a_local_crate_may_bring_a_name_of_the_prelude() {
    for (peer_text, called) in [
        (
            "pub type Result<T> = std::result::Result<T, u8>;\n",
            "pub fn run() -> Result<u8> {\nResult::Ok(1) }",
        ),
        (
            "pub struct Vec;\nimpl Vec { pub fn size() -> u8 { 1 } }\n",
            "pub fn run(_: Vec) -> u8 {\nVec::size() }",
        ),
    ] {
        let consumer = peer(&format!("use peer::*;\n{called}\n"));
        consumer.external("rust: [std, peer]");
        consumer.target(peer_text);
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        let used = [1, 3].map(|line| format!("src/a/mod.rs:{line} uses src/b/mod.rs"));
        let found = used_outside(&consumer, "src/a");
        assert_eq!(found, json!({ "src/b": used }), "{called}");
    }
}
