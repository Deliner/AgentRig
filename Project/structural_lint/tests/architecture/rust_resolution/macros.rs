use super::namesakes::{outgoing, outgoing_of, used_outside};
use crate::structural_lint::tests::architecture::{Consumer, INCOMPLETE, declared};
use serde_json::json;

const REACHING: [(&str, &str); 7] = [
    (
        "[std]",
        "pub fn run() -> i32 { assert!(crate::b::value() == 7); 7 }",
    ),
    (
        "[std]",
        "pub fn run() -> i32 { assert_eq!(format!(\"{}\", crate::b::value()), \"7\"); 7 }",
    ),
    (
        "[std]",
        "use crate::b as format; \
             pub fn run() -> i32 { assert_eq!(format!(\"{}\", format::value()), \"7\"); 7 }",
    ),
    (
        "[std, anyhow]",
        "use anyhow::ensure; pub fn run() { ensure!(crate::b::value() == 7); }",
    ),
    (
        "[std, serde_json]",
        "use serde_json::json; \
             pub fn run() { let _ = json!({\"key\": [crate::b::value()]}); }",
    ),
    (
        "[std]",
        "macro_rules! value { ($x:expr) => { $crate::b::value() + $x }; } \
             pub fn run() -> i32 { value!(0) }",
    ),
    (
        "[std]",
        "macro_rules! make { ($name:ident) => { pub struct $name; \
             impl $name { pub fn get() -> i32 { crate::b::value() } } }; } \
             make!(Made); pub fn run() -> i32 { self::Made::get() }",
    ),
];

#[test]
fn macro_arguments_and_definitions_reach_local_items() {
    for (external, source) in REACHING {
        let consumer = declared(external, source);
        consumer.passes();
        consumer.cycles();
    }
}

// DECISION: D136
#[test]
fn macros_imported_from_external_crates_stay_external() {
    for source in [
        "use custom::assert; pub fn run() { assert!(true); }",
        "use custom::*; pub fn run() { assert!(true); }",
        "use custom::made; mod page { use super::*; pub fn run() { made!(true); } }",
        "use custom::made; mod page { use super::made; pub fn run() { made!(true); } }",
        "use custom::made; mod page { pub fn run() { use super::*; made!(true); } }",
        "use custom::{custom, Held}; mod page { use super::*; pub fn run() { custom!(true); } }",
        "pub fn run() { use custom::*; custom!(true); }",
        "pub fn run() { use custom::{made, other}; use std::fmt::*; made!(true); }",
        "pub fn run() { use custom::*; println!(\"1\"); }",
        "pub fn run() { use custom as near; near::made!(true); }",
    ] {
        declared("[std, custom]", source).passes();
    }
}

#[test]
fn macros_of_unknown_provenance_are_incomplete() {
    for source in [
        "pub fn run() { generate!(crate::b::value()); }",
        "pub fn run() { use custom::assert; assert!(true); }",
        "pub fn run() { assert!({ use custom::assert; assert!(true); true }); }",
        "use anyhow::*;\npub fn run() { use custom::*; made!(true); }",
    ] {
        declared("[std, anyhow, serde_json, custom]", source).fails(INCOMPLETE);
    }
}

// DECISION: D136
#[test]
fn a_macro_argument_names_a_crate_after_leading_colons() {
    for used in [
        "vec![0; ::core::cmp::max(2, 1)].len()",
        "{ assert!({ {} ::core::cmp::max(2, 1) } == 2); 2 }",
        "{ let size = 3; assert!(size > ::core::cmp::max(2, 1)); size }",
    ] {
        let entry = format!("pub mod core;\npub fn make() -> usize {{ {used} }}\n");
        let directory = [
            ("src/parser/mod.rs", entry.as_str()),
            ("src/parser/core.rs", "pub const LIMIT: usize = 1;\n"),
        ];
        let app = "pub fn run() -> usize { crate::parser::make() }\n";
        let expected = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
        assert_eq!(outgoing(app, &directory), expected, "{used}");
    }
}

// DECISION: D136
#[test]
fn a_name_after_colons_in_a_macro_is_not_always_a_crate() {
    for app in [
        "macro_rules! crates { ($(::$name:ident),*) => { 1 } }\n\
         pub fn run() -> u8 { crates!(::serde, ::anyhow) }\n",
        "macro_rules! owned { ($owner:ident) => { $owner::inner::run() } }\n\
         pub mod inner { pub fn run() -> u8 { 1 } } pub fn run() -> u8 { owned!(self) }\n",
        "macro_rules! joined { ($($part:ident)*) => { $($part)::*::inner::run() } }\n\
         pub mod inner { pub fn run() -> u8 { 1 } } pub fn run() -> u8 { joined!(crate app) }\n",
        "pub trait Kind { type Size; } impl Kind for u8 { type Size = Size; }\n\
         pub struct Size; impl Size { pub fn get() -> u8 { 1 } }\n\
         pub fn run() { assert_eq!(<u8 as Kind>::Size::get(), 1); }\n",
        "pub trait Kind<T> { type Size; } impl Kind<u8> for u8 { type Size = Size; }\n\
         pub struct Size; impl Size { pub fn get() -> u8 { 1 } }\n\
         pub fn run() { assert_eq!(<u8 as Kind<u8>>::Size::get(), 1); }\n",
        "use std::f32::consts;\n\
         pub fn run() { assert!(std::f32::consts::PI > consts::E); }\n",
        "pub mod default { pub struct Size; impl Size { pub fn get() -> u8 { 1 } } }\n\
         use default::Size; pub fn make() -> Size { Size }\n\
         pub fn run() { assert_eq!(default::Size::get(), 1); }\n",
        "pub mod union { pub struct Size; impl Size { pub fn get() -> u8 { 1 } } }\n\
         use union::Size; pub fn make() -> Size { Size }\n\
         pub fn run() { assert_eq!(union::Size::get(), 1); }\n",
        "pub mod gen { pub struct Size; impl Size { pub fn get() -> u8 { 1 } } }\n\
         use gen::Size; pub fn make() -> Size { Size }\n\
         pub fn run() { assert_eq!(gen::Size::get(), 1); }\n",
    ] {
        let directory = [("src/parser/mod.rs", "pub const LIMIT: usize = 1;\n")];
        assert_eq!(outgoing(app, &directory), json!({}), "{app}");
    }
}

// DECISION: D136
#[test]
fn a_macro_body_names_the_module_before_colons() {
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod count;\npub use count::count;\n",
        ),
        (
            "src/parser/count.rs",
            "pub const LIMIT: u8 = 1;\n\
             pub fn count<T>() -> u8 { 1 }\n",
        ),
    ];
    let named = "macro_rules! take { ($name:ident) => { $crate::parser::count::$name } }\n\
        pub fn run() -> u8 { take!(LIMIT) }\n";
    let typed = |kind: &str| {
        let call = format!("$crate::parser::count::<{kind}>()");
        format!("macro_rules! take {{ () => {{ {call} }} }}\npub fn run() -> u8 {{ take!() }}\n")
    };
    let imported = |kind: &str| {
        let call = format!("format!(\"{{}}\", count::<{kind}>()).len()");
        format!("use crate::parser::count; pub fn run() -> usize {{ {call} }}\n")
    };
    let item = "<Vec<u8> as IntoIterator>::Item";
    for (app, file) in [
        (named.to_owned(), "src/parser/count.rs"),
        (typed("u8"), "src/parser/mod.rs"),
        (typed(item), "src/parser/mod.rs"),
        (imported("u8"), "src/parser/mod.rs"),
        (imported(item), "src/parser/mod.rs"),
    ] {
        let used = json!({"src/parser": [format!("src/app/mod.rs:1 uses {file}")]});
        assert_eq!(outgoing(&app, &directory), used, "{app}");
    }
}

// DECISION: D136
#[test]
fn a_macro_body_names_what_the_place_of_its_call_can_see() {
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod facade;\nmod lexer;\nmod words;\n",
        ),
        (
            "src/parser/facade.rs",
            "pub use super::words::*;\npub use super::lexer::*;\n",
        ),
        (
            "src/parser/lexer.rs",
            "pub mod tools { pub fn run() -> u8 { 1 } }\n",
        ),
        (
            "src/parser/words.rs",
            "mod tools { pub fn run() -> u8 { 2 } }\npub fn other() -> u8 { tools::run() }\n",
        ),
    ];
    let closed = "macro_rules! note { ($e:expr) => { $crate::app::inner::write($e) } }\n\
        pub mod inner { fn write(value: u8) -> u8 { value } pub fn run() -> u8 { note!(1) } }\n";
    assert_eq!(outgoing(closed, &directory), json!({}));
    let open = "macro_rules! note { () => { $crate::parser::facade::tools::run() } }\n\
        pub fn run() -> u8 { note!() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/lexer.rs"]});
    assert_eq!(outgoing(open, &directory), used);
}

#[test]
fn a_macro_is_told_from_another_item_of_its_name() {
    for app in [
        "pub mod words { pub use std::fmt::Debug; }\nuse words::*;\n\
         #[derive(Debug)] pub struct Held;\npub fn run(held: &dyn Debug) -> usize { size_of_val(held) }\n",
        "pub mod words { pub trait Debug {} }\nuse words::*;\n\
         #[derive(Debug)] pub struct Held;\nimpl self::words::Debug for Held {}\n",
        "pub mod words { pub struct line { pub size: u32 } }\nuse words::*;\n\
         pub fn run(held: line) -> u32 { held.size + line!() }\n",
        "use std::debug_assert as check;\npub fn check() {}\npub fn run() { check(); check!(true); }\n",
    ] {
        let directory = [("src/parser/mod.rs", "pub const LIMIT: usize = 1;\n")];
        assert_eq!(outgoing(app, &directory), json!({}), "{app}");
    }
}

#[test]
fn a_standard_macro_is_known_beside_what_a_block_brings() {
    for source in [
        "pub enum Kind { One, Two }\n\
         pub fn run(kind: Kind) { use Kind::*; match kind { One => println!(\"1\"), Two => {} } }\n",
        "pub fn size() -> u8 { 1 }\n\
         pub mod inner { pub fn run() { use super::*; assert_eq!(size(), 1); } }\n",
        "pub struct Held { pub size: u8 }\n\
         pub fn run() -> usize { use std::mem::offset_of; use std::fmt::*; let _: Option<Error> = None; offset_of!(Held, size) }\n",
        "use std::fmt::*;\npub struct Held { pub size: Option<Error> }\n\
         pub mod inner { pub fn run() -> usize { use super::*; use std::mem::offset_of; offset_of!(Held, size) } }\n",
        "pub fn run() { use std::env; let path = env!(\"PATH\"); let _ = (path, env::args()); }\n",
        "pub fn run() -> Vec<u8> { use std::vec; vec![1] }\n",
        "pub fn run() { use std::pin::pin; let _ = pin!(async { 1 }); }\n",
        "use std::io::Write as _;\npub fn run(out: &mut Vec<u8>) {\n\
         use std::fs::write; let _ = (write!(out, \"1\"), write(\"a\", \"b\")); }\n",
        "pub fn run() -> String { use std::fmt::format; format!(\"{}\", format(format_args!(\"\"))) }\n",
    ] {
        let consumer = declared("[std]", source);
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
    }
}

const EVENT: &str = "#[macro_export]\nmacro_rules! event { () => { $crate::parser::run() } }\n\
    pub mod app;\npub mod parser;\n";

#[test]
fn an_exported_macro_belongs_to_the_directory_that_declares_it() {
    let app = "pub fn run() -> u8 { crate::event!() }\n";
    let library = "pub mod app;\npub mod parser;\npub fn start() -> u8 { app::run() }\n";
    let declared = "#[macro_export] macro_rules! event { () => { $crate::parser::run() } }\n\
        pub fn run() -> u8 { 1 }\n";
    let near = [("src/parser/mod.rs", declared)];
    let far = [
        ("src/parser/mod.rs", "pub mod log;\npub use log::run;\n"),
        ("src/parser/log.rs", declared),
    ];
    for directory in [&near[..], &far] {
        let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
        assert_eq!(outgoing_of(library, app, directory), used);
    }
}

const EXPORTED: &str = "#[macro_export] macro_rules! event { () => { 1 } }\n\
    pub fn run() -> u8 { crate::event!() }\n";

#[test]
fn an_exported_macro_that_platforms_declare_apart_is_the_own_one_of_each() {
    let app = "pub fn run() -> u8 { crate::event!() }\n";
    let parser = [("src/parser/mod.rs", EXPORTED)];
    let library = "#[cfg(unix)] pub mod app;\n#[cfg(not(unix))] pub mod parser;\n";
    assert_eq!(outgoing_of(library, EXPORTED, &parser), json!({}));
    let nested = format!("pub mod inner {{ {app} }}\n{EXPORTED}");
    assert_eq!(outgoing_of(library, &nested, &parser), json!({}));
    let both = [parser[0], ("src/lexer/mod.rs", EXPORTED)];
    let library = "pub mod app;\n#[cfg(unix)] pub mod parser;\n#[cfg(not(unix))] pub mod lexer;\n";
    let used = json!({
        "src/lexer": ["src/app/mod.rs:1 uses src/lexer/mod.rs"],
        "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
    });
    assert_eq!(outgoing_of(library, app, &both), used);
    let root = "#[cfg(unix)] #[macro_export] macro_rules! event { () => { 1 } }\n\
        pub mod app;\n#[cfg(not(unix))] pub mod parser;\n";
    let used = json!({
        "src": ["src/app/mod.rs:1 uses src/lib.rs"],
        "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
    });
    assert_eq!(outgoing_of(root, app, &parser), used);
}

#[test]
fn a_macro_that_the_root_declares_or_opens_belongs_to_the_root() {
    let app = "pub fn run() -> u8 { crate::event!() }\n";
    let parser = ("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n");
    let used = json!({"src": ["src/app/mod.rs:1 uses src/lib.rs"]});
    assert_eq!(outgoing_of(EVENT, app, &[parser]), used);
    let page = "pub fn run() -> u8 { crate::a::page::event!() }\n";
    for (root, app, expected) in [
        (
            "pub use custom::made as other;",
            "pub fn run() -> u8 { crate::other!() }\n",
            json!({}),
        ),
        (
            "pub use custom::made as other;",
            "use crate::other;\npub fn run() -> u8 { other!() }\n",
            json!({"src": ["src/a/mod.rs:1 uses src/lib.rs"]}),
        ),
        (
            "macro_rules! made { () => { 2 } }\npub use custom::made;",
            "pub fn run() -> u8 { crate::made!() }\n",
            json!({}),
        ),
        (
            "pub use custom::*;",
            app,
            json!({"src": ["src/a/mod.rs:1 uses src/lib.rs"]}),
        ),
        (
            "",
            &format!("pub mod page {{ pub use custom::event; }}\n{page}"),
            json!({}),
        ),
    ] {
        let consumer = beside_the_root(root, app, parser);
        consumer.passes();
        assert_eq!(used_outside(&consumer, "src/a"), expected, "{app}");
    }
    let given = format!("pub mod page {{ pub use crate::event; }}\n{page}");
    beside_the_root("pub use custom::*;", &given, parser).fails(INCOMPLETE);
}

#[test]
fn an_external_macro_is_known_beside_an_own_one_of_its_first_name() {
    let root = "#[macro_export] macro_rules! made { () => { 2 } }\npub use custom::made as other;";
    let app = "pub fn run() -> u8 { crate::other!() }\n";
    let parser = ("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n");
    let consumer = beside_the_root(root, app, parser);
    consumer.passes();
    assert_eq!(used_outside(&consumer, "src/a"), json!({}));
}

fn beside_the_root(root: &str, app: &str, (path, text): (&str, &str)) -> Consumer {
    let consumer = declared("[std, custom]", app);
    let library = format!("{root}\n{EVENT}").replace("app", "a");
    consumer.write("src/lib.rs", &library);
    consumer.write(path, text);
    consumer.contract("src");
    consumer.contract("src/parser");
    consumer
}

#[test]
fn a_crate_that_the_root_opens_gives_its_macros() {
    let consumer = declared(
        "[std, custom]",
        "pub fn run() { crate::custom::made!(true); }\n",
    );
    consumer.write("src/lib.rs", "pub use custom;\npub mod a;\npub mod b;\n");
    consumer.passes();
}

#[test]
fn an_exported_macro_belongs_to_its_file_inside_a_module_of_the_root() {
    let library = "pub mod app;\npub mod tools { pub mod log; }\n\
        pub fn start() -> u8 { app::run() }\n";
    let consumer = declared("[std]", "");
    consumer.write("src/lib.rs", library);
    consumer.write("src/app/mod.rs", "pub fn run() -> u8 { crate::event!() }\n");
    let log = "#[macro_export] macro_rules! event { () => { 1 } }\n";
    consumer.write("src/tools/log/mod.rs", log);
    consumer.compiles("src/lib.rs", &[]);
    let used = json!({"src/tools/log": ["src/app/mod.rs:1 uses src/tools/log/mod.rs"]});
    assert_eq!(used_outside(&consumer, "src/app"), used);
}

#[test]
fn a_nearer_macro_is_called_before_an_outer_one_of_its_name() {
    let library = "macro_rules! made { () => { 1 } }\npub mod app;\npub mod parser;\n";
    let parser = [("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n")];
    for app in [
        "macro_rules! made { () => { 2 } }\npub fn run() -> u8 { made!() }\n",
        "pub mod low { macro_rules! made { () => { 2 } }\npub fn run() -> u8 { made!() } }\n",
    ] {
        assert_eq!(outgoing_of(library, app, &parser), json!({}), "{app}");
    }
}
