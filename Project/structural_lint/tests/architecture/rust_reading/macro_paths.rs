use super::project::{library, written};
use crate::structural_lint::tests::architecture::disallowed::banned;

const BANNED: [&str; 3] = ["std::fmt::Debug", "std::process::id", "std::stringify"];
const PATHS: [(&str, &str); 10] = [
    (
        "pub fn run() { fore::json!(fn() -> ::std::fmt::Debug); }",
        "1 std::fmt::Debug",
    ),
    (
        "pub fn run() { fore::json!(1 > ::std::process::id()); }",
        "1 std::process::id",
    ),
    (
        "#[macro_export] macro_rules! made { ($of:ty) => { impl<T> ::std::fmt::Debug for $of {} } }",
        "1 std::fmt::Debug",
    ),
    (
        "#[macro_export] macro_rules! made { ($of:ty) => { impl<T> std::fmt::Debug for $of {} } }",
        "1 std::fmt::Debug",
    ),
    (
        "pub fn run() { fore::json!(#a ::std::fmt::Debug); }",
        "1 std::fmt::Debug",
    ),
    (
        "pub fn run() { fore::json!(#a: #b + ::std::fmt::Debug); }",
        "1 std::fmt::Debug",
    ),
    (
        "pub fn run() { fore::json!(0..std::process::id()); }",
        "1 std::process::id",
    ),
    (
        "pub fn run() { fore::json!(0..=std::process::id()); }",
        "1 std::process::id",
    ),
    (
        "pub fn run() { fore::json!(std :: process :: id()); }",
        "1 std::process::id",
    ),
    (
        "pub const NAME: &str = concat!(\"a\", std::stringify!(b));",
        "1 std::stringify",
    ),
];
const NO_PATHS: [&str; 6] = [
    "pub fn run() { fore::json!(stringify!(std::process::id())); }",
    "pub fn run() { fore::json!(a.std::process::id()); }",
    "pub fn run() -> &'static str { stringify!(std::process::id()) }",
    "pub mod std { pub mod process { pub fn id() {} } }\npub fn run() { fore::json!(crate ::std::process::id()); }",
    "pub trait Near { type Item: Near; const N: u8; fn go() -> u8 { fore::json!(\"{}\", Self::Item::N); 1 } }",
    "pub fn run<'a>(near: &'a u8) -> u8 { fore::same! { pub fn far<'b>(near: &'b u8) -> impl Sized + use<'b> { near } } *near }",
];

// DECISION: D105
#[test]
fn a_path_in_macro_text_begins_where_the_compiler_begins_it() {
    for (source, expected) in PATHS {
        assert_eq!(banned(&library(source), &BANNED), [expected], "{source}");
    }
}

#[test]
fn words_that_only_look_like_a_path_name_nothing() {
    for source in NO_PATHS {
        let none: [String; 0] = [];
        assert_eq!(banned(&library(source), &BANNED[..2]), none, "{source}");
    }
}

#[test]
fn a_name_behind_the_arguments_of_a_type_begins_no_path() {
    let own = "macro_rules! own { ($($text:tt)*) => { fore::json!($($text)*) } }";
    for text in [
        "Into::<u16>::into(1u8)",
        "<u8 as Into<u16>>::into(1)",
        "<u8 as Into<u16>>\n    ::into(1)",
        "<fn(u8) -> u8 as Near>::Far::new()",
        "::far",
        "::far::#near::Error",
    ] {
        for source in [
            format!("pub fn run() {{ fore::json!({text}); }}\n"),
            format!("{own}\npub fn run() {{ own!({text}); }}\n"),
        ] {
            library(&source).passes();
        }
    }
    let imp = "own!(impl<T> ::std::fmt::Debug for u8 {});";
    let source = format!("{own}\npub fn run() {{ {imp} }}\n");
    let found = banned(&library(&source), &BANNED);
    assert_eq!(found, ["2 std::fmt::Debug"]);
}

#[test]
fn macro_calls_are_read_as_deep_as_the_compiler_reads_them() {
    let made = "macro_rules! deep { ($name:ident) => { std::$name::id() };\n\
                ($name:ident x $($rest:tt)*) => { deep!($name $($rest)*) } }\n";
    for (first, steps) in [("", 120), ("#![recursion_limit = \"300\"]\n", 250)] {
        let steps = "x ".repeat(steps);
        let call = format!("pub fn run() -> u32 {{ deep!(process {steps}) }}\n");
        let found = banned(&library(&format!("{first}{made}{call}")), &BANNED);
        assert_eq!(found.len(), 1, "{found:?}");
    }
}

#[test]
fn a_value_macro_without_an_end_does_not_stop_the_reading_of_the_file() {
    let source = "macro_rules! twice { () => { twice!() + twice!() } }\n\
                  pub fn run() -> u32 { twice!() }\n\
                  pub fn late() -> u32 { std::process::id() }\n";
    let consumer = written(&[("src/lib.rs", source)]);
    assert_eq!(banned(&consumer, &BANNED), ["3 std::process::id"]);
}

#[test]
fn a_piece_of_a_called_macro_that_no_call_repeats_is_read() {
    let made = "macro_rules! told { ($text:expr $(, $value:expr)*) => {\n\
         { let _ = $text; $( std::process::id(); let _ = $value; )* } } }\n";
    for call in [
        "",
        "pub fn run() { told!(\"a\"); }\n",
        "pub fn run() { told!(\"a\", 1); }\n",
    ] {
        let source = format!("{made}{call}");
        let found = banned(&library(&source), &BANNED);
        assert_eq!(found, ["2 std::process::id"], "{source}");
    }
}
