use super::disallowed::banned;
use super::rust;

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
