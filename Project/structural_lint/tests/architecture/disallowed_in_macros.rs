use super::disallowed::banned;
use super::{declared, rust};

const IN_MACRO_TEXT: [(&str, &str, &[&str]); 34] = [
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { pub enum Token { File(u8), One } }\npub fn run() -> Token { Token::File(1) }",
        &[],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { pub enum Token { File(u8), One } }\nuse Token::*;\npub fn run() -> [Token; 2] { [File(1), One] }",
        &[],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! errors { ($name:ident { $($kind:ident($of:ty)),* }) => { pub enum $name { $($kind($of)),* } } }\nerrors!(Token { File(u8), Other(u8) });\npub fn run() -> Token { Token::File(1) }",
        &[],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! errors { ($name:ident { $($kind:ident($of:ty)),* }) => { pub enum $name { $($kind($of)),* } } }\nerrors!(Token { File(u8), Other(u8) });\nuse Token::*;\npub fn run() -> [Token; 2] { [File(1), Other(1)] }",
        &[],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! made { () => { pub enum Token { File(u8), One } } }\nmade!();\nuse Token::*;\npub fn run() -> [Token; 2] { [File(1), One] }",
        &[],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! made { () => { pub enum Token { File(u8), One } } }\nmade!();\npub fn run() -> [Token; 2] { [Token::File(1), Token::One] }\npub fn open(_: &File) {}",
        &["5 std::fs::File"],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\npub fn run() { same! { enum Token { File(u8), One } } drop([Token::File(1), Token::One]); }",
        &[],
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! getters { ($($name:ident($of:ty)),*) => { $( pub fn $name(&self) -> $of { 1 } )* } }\npub struct Near;\nimpl Near { getters!(id(u32), size(u8)); }",
        &[],
    ),
    (
        "std::process::id",
        "use std::process::*;\npub fn run() -> u32 { thread_local! { static id: u32 = 1; } id.with(|one| *one) }",
        &[],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { () => { fn read(_: &str) -> u8 { 1 } } }\npub fn run() -> u8 { made!(); read(\"a\") }",
        &[],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { () => { fn read(_: &str) -> u8 { 1 } } }\npub fn run() -> u8 { made!(); read(\"a\") }\npub fn far() -> bool { read(\"a\").is_ok() }",
        &["4 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { () => { let _ = 1; } }\npub fn run() -> bool { made!(); read(\"a\").is_ok() }",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { () => { impl Near { fn read(&self) {} } } }\npub fn run() -> bool { struct Near; made!(); Near.read(); read(\"a\").is_ok() }",
        &["3 std::fs::read"],
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! lazy { (static ref $name:ident: $of:ty = $value:expr;) => { pub fn $name() -> $of { $value } } }\nlazy! { static ref near: u32 = id(); }",
        &["3 std::process::id"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { pub fn near(name: &str) -> bool { read(name).is_ok() } }",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! test { ($name:ident, $body:expr) => { pub fn $name() { let _ = $body; } } }\ntest!(near, { let name = \"a\"; read(name); });",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! test { ($name:ident, $body:expr) => { pub fn $name() { let _ = $body; } } }\ntest!(near, { let name = \"a\"; read(name) });",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! test { ($name:ident, $body:expr) => { pub fn $name() { let _ = $body; } } }\ntest!(near, |name: &str| { read(name) });",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! test { ($name:ident, $body:expr) => { pub fn $name() { let _ = $body; } } }\ntest!(near, read(\"a\"));",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! test { ($name:ident, $body:expr) => { pub fn $name() { let _ = $body; } } }\npub const NAME: &str = \"a\"; test!(near, read(NAME).is_ok());",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\nsame! { pub fn near(name: &str) -> Held { read(name); Held } }\npub struct Held;",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! listed { ($name:ident = $value:expr) => { pub fn $name() { let _ = $value; } } }\nlisted!(near = [read(NAME)]);\npub const NAME: &str = \"a\";",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! listed { ($name:ident => $value:expr) => { pub fn $name() { let _ = $value; } } }\nlisted!(near => [read(NAME)]);\npub const NAME: &str = \"a\";",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! listed { ($name:ident: $value:expr) => { pub fn $name() { let _ = $value; } } }\nlisted!(near: read(NAME));\npub const NAME: &str = \"a\";",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! shown { ($value:expr) => { $value } }\npub fn run(name: &str) -> bool { shown!(read(name)).is_ok() }",
        &["3 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! made { () => {}; (near) => { made!(); } }\nmade!(near);\npub fn run() -> bool { read(\"a\").is_ok() }",
        &["4 std::fs::read"],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! errors { ($name:ident, [$($kind:ident($of:ty)),*]) => { pub enum $name { $($kind($of)),* } } }\nerrors!(Token, [File(u8), Other(u8)]);",
        &[],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! errors { (fn $size:ident() $body:block $name:ident { $($kind:ident($of:ty)),* }) => { pub enum $name { $($kind($of)),* } } }\nerrors!(fn size() {} Token { File(u8), Other(u8) });",
        &[],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! errors { (type $size:ident = $from:ty; $name:ident { $($kind:ident($of:ty)),* }) => { pub enum $name { $($kind($of)),* } } }\nerrors!(type Size = u8; Token { File(u8), Other(u8) });",
        &[],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! errors { ($($kind:ident($of:ty)),*) => { pub enum Token { $($kind($of)),* } } }\nerrors! { File(u8), Other(u8) }",
        &[],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\npub enum Kind { One }\nuse Kind::*;\nsame! { pub fn Kind() -> u8 { MAX } }\npub fn run() -> [u8; 1] { drop(One); [MAX] }",
        &["6 std::u8::MAX"],
    ),
    (
        "std::mem::size_of_val",
        "use std::mem::*;\npub const NAME: u8 = 1;\nthread_local! { static ONE: [u8; size_of_val(&NAME)] = [1]; }\npub fn run() { ONE.with(|_| ()) }",
        &["3 std::mem::size_of_val"],
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! made { () => { pub const ONE: u8 = 1; thread_local! { static id: u32 = 1; } } }\nmade!();\npub fn run() -> u32 { id.with(|one| *one) }",
        &[],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\nmacro_rules! bound { ($name:ident) => { let $name = 1; drop($name); } }\npub fn run() -> bool { let near = read(\"a\").is_ok();\nbound!(read); near }",
        &["3 std::fs::read"],
    ),
];

// DECISION: D105
#[test]
fn a_name_that_macro_text_declares_is_told_from_one_that_it_calls() {
    for (path, source, expected) in IN_MACRO_TEXT {
        let consumer = rust(&format!("{source}\n"));
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(banned(&consumer, &[path]), expected, "{source}");
    }
}

const HANDED: [[&str; 3]; 16] = [
    [
        "$open:vis $name:ident",
        "pub struct $name(pub u8);",
        "made!(pub File);",
    ],
    [
        "$open:vis $name:ident",
        "$open struct $name(pub u8);",
        "made!(pub(in crate::a) File);",
    ],
    [
        "$open:vis $name:ident, $of:ty",
        "pub struct $name(pub $of);",
        "made!(pub File, u8);",
    ],
    [
        "$open:vis $name:ident: $of:ty",
        "pub struct $name(pub $of);",
        "made! { pub File: u8 }",
    ],
    [
        "$(#[$note:meta])* $name:ident",
        "$(#[$note])* pub struct $name(pub u8);",
        "made! { #[derive(Debug)] File }",
    ],
    [
        "$of:ty => $name:ident",
        "pub struct $name(pub $of);",
        "made!(u8 => File);",
    ],
    [
        "name = $name:ident",
        "pub struct $name(pub u8);",
        "made!(name = File);",
    ],
    [
        "name: $name:ident",
        "pub struct $name(pub u8);",
        "made! { name: File }",
    ],
    [
        "$of:tt $name:ident",
        "pub struct $name(pub $of);",
        "made!(u8 File);",
    ],
    [
        "$text:literal $name:ident",
        "pub struct $name(pub u8);",
        "made!(\"file\" File);",
    ],
    [
        "$($name:ident)|*",
        "$( pub struct $name(pub u8); )*",
        "made!(Other | File);",
    ],
    [
        "$($key:literal => $name:ident),*",
        "$( pub struct $name(pub u8); )*",
        "made! { 1 => Other, 2 => File }",
    ],
    [
        "$($key:literal => $name:ident($of:ty)),*",
        "$( pub struct $name(pub $of); )*",
        "made! { 1 => Other(u8), 2 => File(u8) }",
    ],
    [
        "$name:ident($of:ty, $text:literal)",
        "pub struct $name(pub $of);",
        "made! { File(u8, \"no file\") }",
    ],
    [
        "$name:ident($text:literal)",
        "pub struct $name(pub u8); impl $name { pub const TEXT: &'static str = $text; }",
        "made! { File(\"no file\") }",
    ],
    [
        "$all:ident = $($name:ident($of:ty))|*",
        "$( pub struct $name(pub $of); )*",
        "made! { Error = Other(u8) | File(u8) }",
    ],
];

// DECISION: D105
#[test]
fn a_type_that_an_own_macro_makes_of_a_word_is_no_disallowed_one() {
    for [pattern, body, call] in HANDED {
        let source = format!(
            "use std::fs::*;\nmacro_rules! made {{ ({pattern}) => {{ {body} }} }}\n{call}\n\
             pub fn run() -> u8 {{ let near: File = File(1); near.0 }}\n"
        );
        let consumer = rust(&source);
        consumer.compiles("src/lib.rs", &[]);
        let silent: [&str; 0] = [];
        assert_eq!(banned(&consumer, &["std::fs::File"]), silent, "{source}");
    }
}

const MADE: [(&str, &str); 10] = [
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! made { ($name:ident($of:ty)) => { pub struct $name(pub $of); } }\npub fn run() -> u8 { made! { File(u8) } File(1).0 }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! made { ($name:ident($value:ident)) => { fn $name($value: u8) -> u8 { $value } } }\npub fn run() -> u8 { made! { id(near) } id(1) }",
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\nmacro_rules! made { ($($name:ident($value:literal)),*) => { $( pub const $name: u8 = $value; )* } }\nmade! { MAX(1), MIN(2) }\npub fn run() -> u8 { MAX }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\npub fn run() -> u32 { fn deep() -> u32 { id() }\nsame! { fn id() -> u32 { 1 } }\ndeep() }",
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
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\npub fn run() -> u32 { same! { { hidden!(); id() } } }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\nmacro_rules! same { ($($text:tt)*) => { $($text)* } }\npub fn run() -> u32 { same! { hidden!(); } id() }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\npub fn run() -> u32 { hidden!(); { id() } }",
    ),
    (
        "std::process::id",
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\nmacro_rules! outer { () => { hidden!(); } }\npub fn run() -> u32 { outer!(); id() }",
    ),
];

// DECISION: D105
#[test]
fn a_name_that_an_own_macro_makes_hides_the_disallowed_one_in_its_whole_block() {
    for (path, source) in MADE {
        let consumer = rust(&format!("{source}\n"));
        consumer.compiles("src/lib.rs", &[]);
        let silent: [&str; 0] = [];
        assert_eq!(banned(&consumer, &[path]), silent, "{source}");
    }
}

const BESIDE_A_MACRO: [(&str, &str, &[&str]); 16] = [
    (
        "std::process::exit",
        "use std::process::*;\nconst CODE: i32 = 1;\nmacro_rules! job { ($name:ident, $value:expr) => { pub fn $name() { $value; } } }\njob!(stop, exit(CODE));\npub fn run() { exit(2) }",
        &["4 std::process::exit", "5 std::process::exit"],
    ),
    (
        "std::process::exit",
        "use std::process::*;\nfn code() -> i32 { 1 }\nmacro_rules! job { ($name:ident, $value:expr) => { pub fn $name() { $value; } } }\njob!(stop, exit(code()));\npub fn run() { exit(2) }",
        &["4 std::process::exit", "5 std::process::exit"],
    ),
    (
        "std::process::exit",
        "use std::process::*;\npub struct Near { pub code: i32 } const NEAR: Near = Near { code: 1 };\nmacro_rules! job { ($name:ident, $value:expr) => { pub fn $name() { $value; } } }\njob!(stop, exit(NEAR.code));\npub fn run() { exit(2) }",
        &["4 std::process::exit", "5 std::process::exit"],
    ),
    (
        "std::process::exit",
        "use std::process::*;\nmacro_rules! job { ($name:ident, $value:expr) => { pub fn $name() { $value; } } }\njob!(stop, exit(i32::MAX));\npub fn run() { exit(2) }",
        &["3 std::process::exit", "4 std::process::exit"],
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
        "use std::process::*;\nmacro_rules! hidden { () => { fn id() -> u32 { 1 } } }\npub fn run() -> u32 { { hidden!(); drop(id()); }\nid() }",
        &["4 std::process::id"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\npub mod near { macro_rules! made { () => { pub fn read() {} } } made!(); }\nmacro_rules! made { () => { pub fn one() {} } }\nmade!();\npub fn run() -> bool { read(\"a\").is_ok() }",
        &["5 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\npub mod near { macro_rules! made { () => { fn read() {} } } pub fn one() { made!(); read() } }\nmacro_rules! made { () => { let _ = 1; } }\npub fn run() -> bool { made!(); read(\"a\").is_ok() }",
        &["4 std::fs::read"],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\npub mod near { macro_rules! thread_local { () => { pub fn read() {} } } thread_local!(); }\nthread_local! { static ONE: u8 = 1; }\npub fn run() -> bool { ONE.with(|_| read(\"a\")).is_ok() }",
        &["4 std::fs::read"],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\nmacro_rules! made { () => { pub fn File() {} } }\nmade!();\npub fn run(_: &File) {}",
        &["4 std::fs::File"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run() -> u8 { std::println!(\"{}\", MAX);\nMAX }",
        &["3 std::u8::MAX"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run(near: u8) -> u8 { std::assert_eq!(near, MAX);\nnear + MAX }",
        &["3 std::u8::MAX"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run(near: u8) -> u8 { ::core::debug_assert!(near < 3, \"{}\", MAX);\nnear + MAX }",
        &["3 std::u8::MAX"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run() -> u8 { drop(std::vec![1, MAX]);\nMAX }",
        &["3 std::u8::MAX"],
    ),
    (
        "std::process::id",
        "use std::process::*;\npub fn run() -> u32 { std::println!(\"{:?}\", id as fn() -> u32);\nid() }",
        &["3 std::process::id"],
    ),
];

// DECISION: D105
#[test]
fn a_macro_hides_no_disallowed_name_that_it_does_not_make() {
    for (path, source, expected) in BESIDE_A_MACRO {
        let consumer = rust(&format!("{source}\n"));
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(banned(&consumer, &[path]), expected, "{source}");
    }
}

const FOREIGN: [(&str, &str); 2] = [
    (
        "macro_rules! made { () => {} }",
        "pub mod near { macro_rules! made { () => { pub fn id() {} } } made!(); }\npub fn run() -> u32 { other::made!();\nid() }",
    ),
    (
        "macro_rules! made { ($name:ident = $value:expr, $text:literal) => { let _ = $value; } }",
        "\npub fn run() {\nother::made!(id = id(), \"start\"); }",
    ),
];

// DECISION: D105
#[test]
fn a_macro_of_another_crate_takes_a_call_and_makes_no_name_of_an_own_macro() {
    for (macros, source) in FOREIGN {
        let source = format!("use std::process::*;\n{source}\n");
        let consumer = declared("[std, other]", &source);
        consumer.write("other.rs", &format!("#[macro_export]\n{macros}\n"));
        consumer.compiles("other.rs", &["--crate-name", "other"]);
        consumer.compiles("src/lib.rs", &["--extern", "other"]);
        let found = banned(&consumer, &["std::process::id"]);
        assert_eq!(found, ["4 std::process::id"], "{source}");
    }
}

#[test]
fn a_long_list_in_macro_text_is_read_once() {
    let table = "macro_rules! table { ($($text:tt)*) => {} }\npub enum Kind { A }\n";
    let lines = "(Kind::A, 1), name(a.b, c), (id(), 1),\n".repeat(3000);
    let among_items = format!("use std::process::*;\n{table}table! {{ {lines} }}\n");
    let in_a_block =
        format!("use std::process::*;\n{table}pub fn run() {{ table! {{ {lines} }} }}\n");
    for source in [among_items, in_a_block] {
        let consumer = rust(&source);
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["std::process::id"]);
        assert_eq!(found.len(), 3000);
    }
}
