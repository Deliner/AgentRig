use super::namesakes::used_outside;
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::{Consumer, INCOMPLETE, declared, messages, rust};
use serde_json::json;
use std::fs;

const ROOTS: &str = "rust_roots: [src/lib.rs, src/b/mod.rs]";
const PEER: &str = "peer: src/b/mod.rs";

const HIDDEN: [(fn(&Consumer), &str); 8] = [
    (
        |consumer| {
            consumer.write("src/lib.rs", "extern crate peer as own;\npub mod a;\n");
            consumer.source("pub fn run() { own::Missing::call(); }");
        },
        "unresolved Rust name own::Missing::call",
    ),
    (
        |consumer| fs::remove_file(consumer.root.join("src/b/mod.rs")).unwrap(),
        "the crate root is absent from source inventory",
    ),
    (
        |consumer| consumer.configure(ROOTS, "rust_roots: [src/lib.rs]"),
        "must appear in rust_roots",
    ),
    (
        |consumer| consumer.configure(PEER, "peer: ../outside.rs"),
        "project-relative",
    ),
    (
        |consumer| {
            consumer.configure(PEER, "peer: src/b/mod.rs\n        serde: src/lib.rs");
            consumer.source("pub use peer::Value;");
            consumer.target("pub use serde::a::Value;");
        },
        "unresolved Rust name serde::a::Value",
    ),
    (
        |consumer| consumer.target("pub use peer::Value;"),
        "unresolved Rust name peer::Value",
    ),
    (
        |consumer| {
            consumer.configure(PEER, "peer: src/b/mod.rs\n        serde: src/b/mod.rs");
            consumer.source("#[derive(serde::Deserialize)] pub struct Value;");
        },
        "unresolved Rust name serde::Deserialize",
    ),
    (
        |consumer| consumer.source("use peer::Missing;"),
        "unresolved Rust name peer::Missing",
    ),
];

pub(super) fn peer(source: &str) -> Consumer {
    let consumer = rust(source);
    let crates = format!("{ROOTS}\n      rust_crates:\n        {PEER}");
    consumer.configure("rust_roots: [src/lib.rs]", &crates);
    consumer
}

#[test]
fn local_crate_edges_match_compiled_consumers() {
    for source in [
        "pub fn run() -> i32 { peer::value() }",
        "use peer as service; pub fn run() -> i32 { service::value() }",
        "pub fn run() -> i32 { ::peer::value() }",
    ] {
        let consumer = peer(source);
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        consumer.passes();
        consumer.write("src/a/part.rs", "pub fn seven() -> i32 { 7 }\n");
        consumer.target(
            "#[path = \"../a/part.rs\"] mod part;\npub fn value() -> i32 { part::seven() }\n",
        );
        consumer.contract("src/a");
        consumer.fails("directory dependency cycle");
    }
}

#[test]
fn a_crate_that_only_writes_about_macro_crates_is_read_as_any_other() {
    for words in [
        "//! Helps to write `#[proc_macro]`.\n",
        "// not a #[proc_macro_derive(Own)] crate\n",
        "pub const MARK: &str = \"#[proc_macro_attribute]\";\n",
    ] {
        let consumer = peer("pub fn run() -> i32 { peer::value() }\n");
        consumer.target(&format!("{words}pub fn value() -> i32 {{ 7 }}\n"));
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        let expected = json!({"src/b": ["src/a/mod.rs:1 uses src/b/mod.rs"]});
        assert_eq!(used_outside(&consumer, "src/a"), expected, "{words}");
    }
}

#[test]
fn a_macro_crate_is_known_by_its_attributes_under_a_condition_too() {
    for attribute in [
        "#[proc_macro]",
        "# [ proc_macro ]",
        "#[cfg_attr(unix, proc_macro)]",
    ] {
        let consumer = peer("peer::made!();\n");
        consumer.target(&format!(
            "extern crate proc_macro;\n{attribute}\n\
             pub fn made(text: proc_macro::TokenStream) -> proc_macro::TokenStream {{ text }}\n"
        ));
        consumer.compiles_macros("src/b/mod.rs");
        consumer.external("rust: [std, proc_macro]");
        consumer.fails("local crate macro expansion is not analyzed");
    }
}

#[test]
fn a_standard_name_in_a_macro_is_not_sought_in_a_local_crate_opened_by_a_glob() {
    let consumer = peer(
        "use peer::*; macro_rules! body { () => { \
         #[allow(clippy::all, rustdoc::all)] #[rustfmt::skip] fn made() {} }; } \
         pub fn run() -> i32 { body!(); value() }",
    );
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
}

#[test]
fn local_crates_cannot_hide_incomplete_analysis() {
    for (hide, expected) in HIDDEN {
        let consumer = peer("use peer::Value; pub fn run() { Value::call(); }");
        consumer.target("pub struct Value;");
        consumer.external("rust: [std, peer, serde]");
        hide(&consumer);
        consumer.rejects(expected);
    }
}

#[test]
fn two_crates_that_name_each_other_see_each_other() {
    let names = format!("{PEER}\n        base: src/lib.rs");
    for (library, source, peer_source, used) in [
        (
            "pub mod a;\n",
            "pub struct Thing;\n#[cfg(test)] mod checks { use peer::{make, Thing};\n\
             pub fn run() -> Thing { make() } }\n",
            "pub use base::a::Thing;\npub fn make() -> Thing { Thing }\n",
            json!({}),
        ),
        (
            "pub mod a;\npub mod peer { pub fn own() {} }\n",
            "pub struct Thing;\npub fn run() { crate::peer::own() }\n",
            "pub use base::a::Thing;\n",
            json!({"src": ["src/a/mod.rs:2 uses src/lib.rs"]}),
        ),
    ] {
        let consumer = peer(source);
        consumer.configure(PEER, &names);
        consumer.write("src/lib.rs", library);
        consumer.target(peer_source);
        consumer.compiles("src/lib.rs", &["--crate-name", "base"]);
        consumer.compiles(
            "src/b/mod.rs",
            &["--crate-name", "peer", "--extern", "base"],
        );
        let found = consumer.lint();
        let told = messages(&found).join(
            "
",
        );
        assert!(!told.contains(INCOMPLETE), "{told}");
        assert_eq!(used_outside(&consumer, "src/a"), used);
        let back = json!({"src/a": ["src/b/mod.rs:1 uses src/a/mod.rs"]});
        assert_eq!(used_outside(&consumer, "src/b"), back);
    }
}

#[test]
fn a_path_through_a_facade_of_a_whole_crate_counts_only_where_it_ends() {
    let consumer = peer("pub use peer::low::tools::go;\n");
    let low = "src/low/mod.rs";
    consumer.configure(PEER, &format!("{PEER}\n        low: {low}"));
    consumer.configure(ROOTS, &ROOTS.replace("]", &format!(", {low}]")));
    consumer.write("src/lib.rs", "pub mod a;\n");
    consumer.write(low, "pub struct Kind; pub mod tools;\n");
    consumer.write("src/low/tools.rs", "pub fn go() {}\n");
    consumer.contract("src/low");
    consumer.target("pub use low;\n");
    consumer.compiles(low, &["--crate-name", "low"]);
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer", "--extern", "low"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    let expected = json!({"src/low": ["src/a/mod.rs:1 uses src/low/tools.rs"]});
    assert_eq!(used_outside(&consumer, "src/a"), expected);
}

#[test]
fn a_crate_that_names_itself_sees_its_closed_modules() {
    let consumer = rust("pub fn run() -> i32 { own::b::value() }");
    let own = "rust_roots: [src/lib.rs]\n      rust_crates:\n        own: src/lib.rs";
    consumer.configure("rust_roots: [src/lib.rs]", own);
    consumer.write(
        "src/lib.rs",
        "extern crate self as own; pub mod a; mod b;\n",
    );
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
    consumer.cycles();
}

#[test]
fn a_call_into_a_local_crate_takes_the_function_beside_a_module_of_its_name() {
    let consumer = peer("pub fn run() -> i32 { peer::parse() }");
    consumer.target("pub mod parse;\npub use parse::parse;\n");
    consumer.write("src/b/parse.rs", "pub fn parse() -> i32 { 7 }\n");
    consumer.contract("src/b");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
    let used = json!({"src/b": ["src/a/mod.rs:1 uses src/b/mod.rs"]});
    assert_eq!(used_outside(&consumer, "src/a"), used);
}

#[test]
fn a_call_into_a_local_crate_takes_the_open_module_beside_a_closed_one_of_its_name() {
    let consumer = peer("pub fn run() -> i32 { peer::tools::run() }");
    consumer.target("mod words;\nmod lexer;\npub use words::*;\npub use lexer::*;\n");
    let closed =
        "mod tools { pub fn run() -> i32 { 1 } }\npub fn other() -> i32 { tools::run() }\n";
    consumer.write("src/b/words.rs", closed);
    let open = "pub mod tools { pub fn run() -> i32 { 7 } }\n";
    consumer.write("src/b/lexer.rs", open);
    consumer.contract("src/b");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
    let used = json!({"src/b": ["src/a/mod.rs:1 uses src/b/lexer.rs"]});
    assert_eq!(used_outside(&consumer, "src/a"), used);
}

#[test]
fn a_file_of_a_local_crate_is_known_by_every_name_that_leads_to_it() {
    let entry = "pub mod parse;\npub use parse::parse;\npub fn load() -> u8 { 2 }\n";
    let parse = "pub const fn load() -> u8 { 1 }\npub fn parse() -> u8 { 1 }\n";
    for (source, lines) in [
        (
            "use peer::parse as peer;\npub const ONE: [u8; peer::load() as usize] = [1];\n",
            [1, 2],
        ),
        (
            "use peer::parse;\npub mod page {\npub fn run() -> u8 { super::parse::load() }\n}\n",
            [1, 3],
        ),
        (
            "pub fn run() -> u8 { extern crate peer;\npeer::parse::load() }\n\
             pub fn deep() -> u8 { extern crate peer as own;\nown::parse::load() }\n",
            [2, 4],
        ),
    ] {
        let consumer = peer(source);
        consumer.target(entry);
        consumer.write("src/b/parse.rs", parse);
        consumer.contract("src/b");
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        consumer.passes();
        let used = lines.map(|line| format!("src/a/mod.rs:{line} uses src/b/parse.rs"));
        let found = used_outside(&consumer, "src/a");
        assert_eq!(found, json!({ "src/b": used }), "{source}");
    }
}

#[test]
fn a_local_crate_shows_no_module_that_its_own_closed_import_hides() {
    let consumer = peer("pub use peer::time;\npub fn run() -> bool { self::time() }\n");
    consumer.target(
        "mod lexer;\nmod words;\npub use words::*;\nuse lexer::time;\n\
         pub fn time() -> bool { time::Duration::ZERO.is_zero() }\n",
    );
    consumer.write("src/b/lexer.rs", "pub use std::time;\n");
    let hidden = "pub mod time { pub fn id() -> i32 { 1 } }\n";
    consumer.write("src/b/words.rs", hidden);
    consumer.contract("src/b");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
    let used = ["1", "2"].map(|line| format!("src/a/mod.rs:{line} uses src/b/mod.rs"));
    assert_eq!(used_outside(&consumer, "src/a"), json!({"src/b": used}));
}

#[test]
fn a_module_of_a_local_crate_is_no_standard_macro_of_its_name() {
    for (opened, used) in [
        (
            "pub mod format { pub fn value() -> usize { 1 } }",
            "format::value()",
        ),
        (
            "macro_rules! format { () => { 1 } }\n\
             pub mod format { pub fn value() -> usize { format!() } }",
            "format::value()",
        ),
        (
            "#[macro_export] macro_rules! other { () => { 1 } }\n\
             pub mod format { pub fn value() -> usize { 1 } }",
            "format::value()",
        ),
        (
            "pub extern crate alloc;",
            "alloc::string::String::new().len()",
        ),
    ] {
        let name = used.split("::").next().unwrap();
        let consumer = peer(&format!(
            "use peer::{name};\npub fn run() -> usize {{ {used} }}\n\
             pub fn beside() -> String {{ format!(\"\") }}\n\
             pub mod inner {{ use super::*; pub fn text() -> String {{ format!(\"{{}}\", run()) }} }}\n\
             pub mod apart {{ #[macro_export] macro_rules! {name} {{ () => {{ 1 }} }} pub fn run() -> u8 {{ {name}!() }} }}\n"
        ));
        consumer.external("rust: [std, alloc, peer]");
        consumer.target(&format!("{opened}\n"));
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        consumer.passes();
    }
}

#[test]
fn a_macro_of_a_local_crate_is_expanded_under_a_standard_name() {
    for source in [
        "use peer::format;\npub fn run() { format!(); }\n",
        "use peer::format;\npub mod inner { use super::*; pub fn run() { format!(); } }\n",
    ] {
        let consumer = peer(source);
        consumer.write("src/lib.rs", "#![no_std]\npub mod a;\n");
        consumer.target(
            "#![no_std]\npub mod format {}\n#[macro_export] macro_rules! format { () => { () } }\n",
        );
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        consumer.passes();
    }
}

#[test]
fn a_macro_of_a_local_crate_is_expanded_where_the_root_opens_it() {
    let consumer = peer("pub fn run() -> u8 { crate::made!() }\n");
    consumer.write("src/lib.rs", "pub use peer::made;\npub mod a;\n");
    consumer.target("#[macro_export] macro_rules! made { () => { 1 } }\n");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
}

const NAMED_AT_THE_ROOT: [&str; 4] = [
    "extern crate core as std;",
    "#[cfg(unix)] extern crate core as std; #[cfg(windows)] extern crate std;",
    "#[cfg(windows)] extern crate core as std; #[cfg(unix)] extern crate std;",
    "#[cfg(unix)] extern crate std; #[cfg(windows)] extern crate core as std;",
];

#[test]
fn a_ban_holds_whichever_standard_crate_the_root_gives_the_name() {
    let used = "pub fn run(value: [u8; 2]) { std::mem::forget(value) }\n";
    for named in NAMED_AT_THE_ROOT {
        let consumer = declared("[std, core]", used);
        let library = format!("#![no_std]\n{named}\npub mod a;\npub mod b;\n{used}");
        consumer.write("src/lib.rs", &library);
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["core::mem::forget", "std::mem::forget"]);
        assert_eq!(
            found,
            ["1 core::mem::forget", "5 core::mem::forget"],
            "{named}"
        );
    }
}

#[test]
fn a_ban_holds_behind_a_wildcard_of_a_crate_under_another_name() {
    for (named, path) in [
        ("extern crate core as std;", "std"),
        ("extern crate core as own;", "own"),
        (
            "pub mod words { pub extern crate core as own; }",
            "crate::words::own",
        ),
    ] {
        let source =
            format!("use {path}::mem::*;\npub fn run(value: [u8; 2]) {{ forget(value) }}\n");
        let consumer = declared("[std, core]", &source);
        let library = format!("#![no_std]\n{named}\npub mod a;\npub mod b;\n");
        consumer.write("src/lib.rs", &library);
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["core::mem::forget"]);
        assert_eq!(found, ["2 core::mem::forget"], "{library}");
    }
}

#[test]
fn a_ban_by_one_standard_crate_holds_for_the_item_under_another() {
    let source = "pub fn near(value: [u8; 2]) { std::mem::forget(value) }\n\
        pub fn far(value: [u8; 2]) { crate::words::std::mem::forget(value) }\n";
    for path in ["std::mem::forget", "core::mem::forget"] {
        let consumer = declared("[std, core]", source);
        let library = "pub mod a;\npub mod b;\npub mod words { pub extern crate core as std; }\n";
        consumer.write("src/lib.rs", library);
        consumer.compiles("src/lib.rs", &[]);
        let found = [1, 2].map(|line| format!("{line} {path}"));
        assert_eq!(banned(&consumer, &[path]), found);
    }
}

#[test]
fn a_ban_holds_for_each_crate_that_a_condition_gives_one_name() {
    let by_path = "\npub fn run(value: [u8; 2]) { imp::mem::forget(value) }\n";
    let by_wildcard = "use imp::mem::*;\npub fn run(value: [u8; 2]) { forget(value) }\n";
    let near = "#[cfg(unix)] extern crate core as imp;";
    let far = "#[cfg(not(unix))] extern crate std as imp;";
    for source in [by_path, by_wildcard] {
        for lines in [[near, far], [far, near]] {
            for banned_path in ["core::mem::forget", "std::mem::forget"] {
                let consumer = declared("[std, core]", source);
                let library = format!("{}\npub mod a;\npub mod b;\n", lines.join("\n"));
                consumer.write("src/lib.rs", &library);
                consumer.compiles("src/lib.rs", &[]);
                let found = banned(&consumer, &[banned_path]);
                assert_eq!(found, [format!("2 {banned_path}")], "{library}");
            }
        }
    }
}

#[test]
fn a_macro_hands_a_foreign_one_the_names_of_its_own_crate() {
    let told = [
        "pub mod deep { pub fn go() {} }\n\
         #[macro_export] macro_rules! tell { () => { fore::pass!($crate::deep::go()) } }\n",
        "#[macro_export] macro_rules! deep { () => { () } }\n\
         #[macro_export] macro_rules! tell { () => { fore::pass!($crate::deep!()) } }\n",
    ];
    for target in told {
        for near in ["", "pub mod deep;\n"] {
            let consumer = peer("pub fn run() { peer::tell!(); }\n");
            consumer.target(target);
            consumer.write("src/lib.rs", &format!("{near}pub mod a;\n"));
            consumer.write("src/deep/mod.rs", "pub fn go() {}\n");
            consumer.contract("src/deep");
            consumer.contract("src");
            consumer.write(
                "fore.rs",
                "#[macro_export] macro_rules! pass { ($($text:tt)*) => { $($text)* } }\n",
            );
            consumer.external("rust: [std, peer, fore]");
            consumer.compiles("fore.rs", &[]);
            consumer.compiles(
                "src/b/mod.rs",
                &["--crate-name", "peer", "--extern", "fore"],
            );
            consumer.compiles("src/lib.rs", &["--extern", "peer", "--extern", "fore"]);
            consumer.passes();
            let used = json!({"src/b": ["src/a/mod.rs:1 uses src/b/mod.rs"]});
            assert_eq!(used_outside(&consumer, "src/a"), used, "{near}{target}");
            assert_eq!(
                used_outside(&consumer, "src/b"),
                json!({}),
                "{near}{target}"
            );
        }
    }
}

#[test]
fn an_attribute_macro_that_a_crate_opens_under_a_feature_knows_its_helper_attributes() {
    for condition in ["", "#[cfg(feature = \"made\")] "] {
        let consumer = peer("#[peer::made] pub struct Own { #[word(skip)] pub value: u8 }\n");
        consumer.target(&format!("{condition}pub use outer::made;\n"));
        consumer.external("rust: [std, peer, outer]");
        consumer.passes();
    }
}
