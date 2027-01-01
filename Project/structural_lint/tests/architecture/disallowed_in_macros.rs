use super::disallowed::banned;
use super::{declared, rust};

const MADE: [(&str, &str); 26] = [
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { pub enum Token { File(u8), One } }\nuse Token::*;\npub fn run() -> [Token; 2] { [File(1), One] }",
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { pub enum Kind<T = u8> { File(T), Near } }\npub fn run() -> Kind { Kind::Near }",
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! errors { ($name:ident { $($kind:ident($of:ty)),* }) => { pub enum $name { $($kind($of)),* } } }\nerrors!(Token { File(u8), Other(u8) });\nuse Token::*;\npub fn run() -> [Token; 2] { [File(1), Other(1)] }",
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! made { () => { pub enum Token { File(u8), One } } }\nmade!();\nuse Token::*;\npub fn run() -> [Token; 2] { [File(1), One] }",
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! made { ($open:vis $name:ident) => { $open struct $name(pub u8); } }\nmade!(pub(in crate::a) File);\npub fn run() -> u8 { let near: File = File(1); near.0 }",
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! made { ($name:ident($of:ty)) => { pub struct $name(pub $of); } }\npub fn run() -> u8 { made! { File(u8) } File(1).0 }",
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\npub fn run() -> u8 { let near = deep(File(1));\nfn deep(near: File) -> u8 { near.0 }\nsame! { pub struct File(pub u8); }\nnear }",
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\nmacro_rules! made { () => { static mut MAX: u8 = 1; } }\nmade!();\npub fn run() -> u8 { unsafe { MAX } }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { extern \"C\" { fn id() -> u32; } }\npub fn run() -> u32 { unsafe { id() } }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! foreign { ($($name:ident)*) => { extern \"C\" { $(fn $name() -> u32;)* } } }\nforeign! { id other }\npub fn run() -> u32 { unsafe { id() } }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! getters { ($($name:ident($of:ty)),*) => { $( pub fn $name(&self) -> $of { 1 } )* } }\npub struct Near;\nimpl Near { getters!(id(u32), size(u8)); }",
    ),
    (
        "std::process::id",
        "use std::process::*;\ncfg_select! { unix => { fn id() -> u32 { 1 } } _ => { fn id() -> u32 { 2 } } }\npub fn run() -> u32 { id() }",
    ),
    (
        "std::process::id",
        "use std::process::*;\npub fn run() -> u32 { thread_local! { static id: u32 = 1; } id.with(|one| *one) }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! made { () => { pub const ONE: u8 = 1; thread_local! { static id: u32 = 1; } } }\nmade!();\npub fn run() -> u32 { id.with(|one| *one) }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\npub fn run() -> u32 { fn deep() -> u32 { id() }\nsame! { fn id() -> u32 { 1 } }\ndeep() }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\npub fn run() -> u32 { hidden!(); { id() } }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\nmacro_rules! outer { () => { hidden!(); } }\npub fn run() -> u32 { outer!(); id() }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\npub fn run() -> u32 { same! { hidden!(); } id() }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\npub fn run() -> Vec<u32> { vec![{ hidden!(); id() }] }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\npub fn run() -> Vec<u32> { vec![{ same! { fn id() -> u32 { 1 } } id() }] }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { fn id() -> u32 { 1 } pub fn run() -> Vec<u32> { vec![id()] } }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! defined { ($value:expr) => { fn id() -> u32 { 1 } pub fn run() -> u32 { id() + $value } } }\ndefined!(1);",
    ),
    (
        "std::f64::consts::PI",
        "use std::f64::consts::*;\nmacro_rules! angle { ($name:ident.$turn:ident()) => { const $name: f64 = 1.0; pub fn $turn() -> f64 { $name } } }\npub fn run() -> f64 { angle!(PI.sin());\nsin() + PI }",
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { (one) => { pub fn read(_: &str) {} }; (two) => { pub fn near() {} } }\nmade!(one);\npub fn run() { read(\"a\"); }",
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { ($name:ident) => { pub fn $name(_: &str) {} } }\npub mod near { #[cfg(unix)] pub fn read(_: &str) {} #[cfg(not(unix))] made!(read); }\npub fn run() { use self::near::*; read(\"a\"); }",
    ),
    (
        "std::process::id",
        "use std::process::*;\npub fn run() { if false { exit(1) } assert!({ let id = |near: u32| near; id(1) } == 1); }",
    ),
];

// DECISION: D105
#[test]
fn a_name_that_a_macro_may_make_is_no_disallowed_one() {
    for (path, source) in MADE {
        let consumer = rust(&format!("{source}\n"));
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(banned(&consumer, &[path]), [""; 0], "{source}");
    }
}

const BESIDE_A_MACRO: [(&str, &str, &[&str]); 25] = [
    (
        "std::str::from_utf8",
        "pub fn run(near: &[u8]) {\nassert!(std::str::from_utf8(near).is_ok()) }",
        &["2 std::str::from_utf8"],
    ),
    (
        "std::u8::MAX",
        "pub fn run(near: u8) {\nassert!(near < std::u8::MAX) }",
        &["2 std::u8::MAX"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { () => { fn read(_: &str) -> u8 { 1 } } }\npub fn run() -> u8 { made!(); read(\"a\") }\npub fn far() -> bool { read(\"a\").is_ok() }",
        &["4 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { () => { fn read() {} } }\npub fn run() -> bool { read(\"a\").is_ok() }",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { () => { let _ = 1; } }\npub fn run() -> bool { made!(); read(\"a\").is_ok() }",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { () => {}; (near) => { made!(); } }\nmade!(near);\npub fn run() -> bool { read(\"a\").is_ok() }",
        &["4 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\npub mod near { macro_rules! made { () => { pub fn read() {} } } made!(); }\npub fn run() -> bool { read(\"a\").is_ok() }",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! shown { ($value:expr) => { $value } }\npub fn run(name: &str) -> bool { let near = shown!(1) > 0;\nnear && read(name).is_ok() }",
        &["4 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! shown { ($value:expr) => { $value } }\npub fn run(name: &str) -> bool { let near = shown!(read(name)).is_ok();\nnear && read(name).is_ok() }",
        &["3 std::fs::read", "4 std::fs::read"],
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\npub fn run() -> u32 { drop(vec![{ hidden!(); id() }]);\nid() }",
        &["4 std::process::id"],
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\npub fn run() -> u32 { { hidden!(); drop(id()); }\nid() }",
        &["4 std::process::id"],
    ),
    (
        "std::process::id",
        "macro_rules! hidden { () => { fn id() -> u32 { 1 } } }\npub fn run() -> u32 { hidden!(); {\nuse std::process::*;\nid() } }",
        &["4 std::process::id"],
    ),
    (
        "std::process::id",
        "macro_rules! hidden { () => { fn id() -> u32 { 1 } } }\npub fn run() -> u32 { hidden!(); fn deep() -> u32 {\nuse std::process::*;\nid() }\ndeep() + id() }",
        &["4 std::process::id"],
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! word { ($name:ident) => { fn $name() -> u32 { 1 } } }\nword!(id);\npub mod inner { use std::process::*; pub fn run() -> u32 {\nid() } }\npub fn run() -> u32 { id() }",
        &["5 std::process::id"],
    ),
    (
        "std::fmt::Debug",
        "use std::fmt::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { #[derive(Debug)] pub struct Near; }\npub fn run(_: &dyn Debug) {}",
        &["3 std::fmt::Debug", "4 std::fmt::Debug"],
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { pub const NAME: &str = stringify!(id); }\npub fn run() -> u32 { id() }",
        &["4 std::process::id"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run() -> u8 { std::println!(\"{}\", MAX);\nMAX }",
        &["2 std::u8::MAX", "3 std::u8::MAX"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run(near: u8) -> u8 { std::assert_eq!(near, MAX);\nnear + MAX }",
        &["2 std::u8::MAX", "3 std::u8::MAX"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run(near: u8) -> u8 { ::core::debug_assert!(near < 3, \"{}\", MAX);\nnear + MAX }",
        &["2 std::u8::MAX", "3 std::u8::MAX"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run() -> u8 { drop(std::vec![1, MAX]);\nMAX }",
        &["2 std::u8::MAX", "3 std::u8::MAX"],
    ),
    (
        "std::process::id",
        "use std::process::*;\npub fn run() -> u32 { std::println!(\"{:?}\", id as fn() -> u32);\nid() }",
        &["2 std::process::id", "3 std::process::id"],
    ),
    (
        "std::process::id",
        "use std::process::*;\npub fn run() -> u32 { assert!(id() > 0);\nid() }",
        &["2 std::process::id", "3 std::process::id"],
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! word { ($name:ident()) => { fn $name() -> u32 { 1 } } }\npub fn run() -> u32 { drop(vec![{ word!(id()); id() }]);\nid() }",
        &["4 std::process::id"],
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! shown { ($name:ident) => { $name() } }\npub fn run() -> u32 { assert!(shown!(id) > 0);\nid() }",
        &["3 std::process::id", "4 std::process::id"],
    ),
    (
        "std::process::id",
        "use std::process::*;\nuse self::near::Kind::*;\nmacro_rules! said { ($($name:ident)*) => {} }\npub mod near { pub enum Kind { One } said!(Kind id); }\npub fn run() -> u32 { drop(One);\nid() }",
        &["6 std::process::id"],
    ),
];

// DECISION: D105
#[test]
fn a_macro_hides_no_disallowed_name_that_it_does_not_mention_beside_it() {
    for (path, source, expected) in BESIDE_A_MACRO {
        let consumer = rust(&format!("{source}\n"));
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(banned(&consumer, &[path]), expected, "{source}");
    }
}

const FOREIGN: [(&str, &str, &[&str]); 3] = [
    (
        "macro_rules! made { () => {} }",
        "pub fn run() -> u32 { other::made!();\nid() }",
        &["3 std::process::id"],
    ),
    (
        "macro_rules! made { ($name:ident = $value:expr, $text:literal) => { let _ = $value; } }",
        "pub fn run() -> u32 { drop({ other::made!(id = 1, \"start\"); });\nid() }",
        &["3 std::process::id"],
    ),
    (
        "macro_rules! made { ($name:ident) => { fn $name() -> u32 { 1 } } }",
        "pub fn run() -> u32 { other::made!(id);\nid() }",
        &[],
    ),
];

// DECISION: D105
#[test]
fn a_macro_of_another_crate_hides_only_a_name_that_its_call_mentions() {
    for (macros, source, expected) in FOREIGN {
        let source = format!("use std::process::*;\n{source}\n");
        let consumer = declared("[std, other]", &source);
        consumer.write("other.rs", &format!("#[macro_export]\n{macros}\n"));
        consumer.compiles("other.rs", &["--crate-name", "other"]);
        consumer.compiles("src/lib.rs", &["--extern", "other"]);
        let found = banned(&consumer, &["std::process::id"]);
        assert_eq!(found, expected, "{source}");
    }
}

#[test]
fn a_long_list_in_macro_text_is_read_once() {
    let own = "macro_rules! table { ($($text:tt)*) => {} }\npub enum Kind { A }\n";
    let lines = "(Kind::A, 1), name(a.b, c), (id(), 1),\n".repeat(3000);
    let among_items = format!("{own}table! {{ {lines} }}\n");
    let in_a_block = format!("{own}pub fn run() {{ table! {{ {lines} }} }}\n");
    let lines = "(id(), 1),\n".repeat(3000);
    let of_the_standard = format!("pub fn run() -> usize {{ vec![{lines}].len() }}\n");
    for (source, count) in [(among_items, 0), (in_a_block, 0), (of_the_standard, 3000)] {
        let consumer = rust(&format!("use std::process::*;\n{source}"));
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["std::process::id"]);
        assert_eq!(found.len(), count);
    }
}
