use super::project::{compiled, library, written};
use crate::structural_lint::tests::architecture::declared;
use crate::structural_lint::tests::architecture::disallowed::banned;

struct Case {
    ban: &'static str,
    source: &'static str,
    expected: &'static [&'static str],
}

const CASES: [Case; 73] = [
    Case {
        ban: "fore::lone",
        source: "use fore::*;\npub async fn run() { let lone = 1; fore::none!(%lone); }",
        expected: &[],
    },
    Case {
        ban: "fore::lone",
        source: "use fore::*;\npub fn run() { let _ = async { let lone = 1; fore::none!(%lone); }; }",
        expected: &[],
    },
    Case {
        ban: "fore::lone",
        source: "use fore::*;\npub fn run() { const { let lone = 1; fore::none!(%lone); } }",
        expected: &[],
    },
    Case {
        ban: "fore::lone",
        source: "use fore::*;\nmacro_rules! own { ($name:ident) => { let $name = 1; fore::none!(%$name); } }\npub fn run() { own!(lone); }",
        expected: &[],
    },
    Case {
        ban: "fore::lone",
        source: "use fore::*;\nmacro_rules! own { ($name:ident) => { let $name = 1; } }\npub fn run() { own!(lone); fore::none!(%lone); }",
        expected: &[],
    },
    Case {
        ban: "fore::lone",
        source: "use fore::*;\npub fn run() { let lone = 1; fore::none!(%lone); }",
        expected: &[],
    },
    Case {
        ban: "fore::lone",
        source: "use fore::*;\npub fn run() { let lone = 1; let _ = lone; fore::none!(lone); }",
        expected: &[],
    },
    Case {
        ban: "fore::lone",
        source: "use fore::*;\npub fn run() { fore::none!(%lone); let lone = 1; let _ = lone; }",
        expected: &["2 fore::lone"],
    },
    Case {
        ban: "fore::lone",
        source: "use fore::*;\npub fn run() {\nlet lone = lone(); fore::none!({}, lone); }",
        expected: &["3 fore::lone"],
    },
    Case {
        ban: "std::string::String",
        source: "fore::pass! { pub struct String; }\npub fn run(_: String) {}",
        expected: &[],
    },
    Case {
        ban: "fore::lone",
        source: "pub mod low { ::fore::pass! { pub mod fore { pub fn lone() {} } } }\npub mod near { ::fore::pass! { use crate::low::fore; }\npub fn run() {\nfore::lone() } }",
        expected: &[],
    },
    Case {
        ban: "fore::shown::Hash::given",
        source: "pub mod kind { pub struct Kind; impl Kind { fn given() {} pub fn own() { Self::given() } } }\nimpl fore::shown::Hash for kind::Kind { fn run(&self) {\nSelf::given() } }",
        expected: &["3 fore::shown::Hash::given"],
    },
    Case {
        ban: "std::process::Command::new",
        source: "pub struct Command;\npub fn run() {\nlet _ = Command::new(\"a\");\nfore::same! { use std::process::Command; } }",
        expected: &["3 std::process::Command::new"],
    },
    Case {
        ban: "std::default::Default::default",
        source: "pub fn run<T: Default>() {\nfore::json!(T::default()); }",
        expected: &["2 std::default::Default::default"],
    },
    Case {
        ban: "fore::shown::Hash::given",
        source: "pub struct Of<T>(pub T);\nimpl Of<u8> { pub fn given() {} }\nimpl fore::shown::Hash for Of<u16> { fn run(&self) {\nSelf::given() } }",
        expected: &["4 fore::shown::Hash::given"],
    },
    Case {
        ban: "fore::lone",
        source: "fore::same! { use crate::far as near; }\npub mod far { pub fn lone() {} }\npub fn run() { extern crate fore as near;\nnear::lone(); }",
        expected: &["4 fore::lone"],
    },
    Case {
        ban: "std::process::Command::new",
        source: "pub mod made { fore::same! { pub struct Command; } }\nuse made::Command;\npub fn go(_: Command) {}\npub fn run() { use std::process::Command;\nlet _ = Command::new(\"a\"); }",
        expected: &["5 std::process::Command::new"],
    },
    Case {
        ban: "std::process::Command::new",
        source: "pub struct Command;\nimpl Command { pub fn new() {} }\npub fn run() {\nCommand::new();\nfore::json!(use std::process::Command;) }",
        expected: &[],
    },
    Case {
        ban: "core::MAX",
        source: "pub mod one { pub mod core { pub const MAX: usize = 2; } }\nuse one::*;\npub fn run() {\nlet _ = fore::json!(core::MAX); }",
        expected: &[],
    },
    Case {
        ban: "std::println",
        source: "#![no_std]\n#[macro_use] extern crate std;\npub fn run() { println!(); }",
        expected: &["3 std::println"],
    },
    Case {
        ban: "std::assert",
        source: "#![no_implicit_prelude]\npub fn run() { assert!(true); }\n#[test] fn go() {}",
        expected: &["2 std::assert"],
    },
    Case {
        ban: "std::clone::Clone",
        source: "#![no_implicit_prelude]\n#[derive(Clone)] pub struct A;",
        expected: &["2 std::clone::Clone"],
    },
    Case {
        ban: "std::string::String",
        source: "#![no_std]\nuse fore::owned::*;\npub fn run(_: String) {}",
        expected: &[],
    },
    Case {
        ban: "std::vec",
        source: "#![no_std]\nuse fore::owned::*;\npub fn run() { vec![] }",
        expected: &[],
    },
    Case {
        ban: "std::option::Option",
        source: "#![no_std]\nuse fore::owned::*;\npub fn run(_: Option<String>) {}",
        expected: &["3 std::option::Option"],
    },
    Case {
        ban: "std::string::String",
        source: "#![no_implicit_prelude]\nuse ::fore::owned::*;\npub fn run(_: String) {}",
        expected: &[],
    },
    Case {
        ban: "std::string::String",
        source: "#[no_implicit_prelude] pub mod near { pub mod low { use ::fore::owned::*;\npub fn run(_: String) {} } }\npub fn run(_: String) {}",
        expected: &["3 std::string::String"],
    },
    Case {
        ban: "std::fmt::Debug",
        source: "use fore::shown::*;\npub struct A;\nimpl Debug for A {}",
        expected: &[],
    },
    Case {
        ban: "std::hash::Hash",
        source: "use fore::shown::*;\npub struct A;\nimpl Hash for A {}",
        expected: &[],
    },
    Case {
        ban: "std::fmt::Debug",
        source: "pub fn run() { fore::json!(Debug); fore::json!{ derive: Debug } }",
        expected: &[],
    },
    Case {
        ban: "std::fmt::Debug",
        source: "use std::fmt::*;\n#[derive(Debug)] pub struct A;\npub fn run(_: &dyn Debug) {}",
        expected: &["2 std::fmt::Debug", "3 std::fmt::Debug"],
    },
    Case {
        ban: "std::fmt::Debug",
        source: "#[::core::prelude::v1::derive(Clone, Debug)] pub struct A;",
        expected: &["1 std::fmt::Debug"],
    },
    Case {
        ban: "std::fmt::Debug",
        source: "use std::prelude::v1::derive as make;\n#[make(Debug)] pub struct A;",
        expected: &["2 std::fmt::Debug"],
    },
    Case {
        ban: "std::fmt::Debug",
        source: "#[macro_export] macro_rules! made { () => {\n#[derive(Debug)] pub struct A; } }",
        expected: &["2 std::fmt::Debug"],
    },
    Case {
        ban: "std::fmt::Debug",
        source: "#[macro_export] macro_rules! made { () => { #[derive(Lost)] pub struct A; } }",
        expected: &[],
    },
    Case {
        ban: "std::f64::consts::PI",
        source: "use std::f64::consts::*;\npub fn run() -> f64 {\nfore::json!(&raw const PI);\nPI }",
        expected: &["3 std::f64::consts::PI", "4 std::f64::consts::PI"],
    },
    Case {
        ban: "std::println",
        source: "#[macro_export] macro_rules! told { () => {\nprintln!(\"a\") } }",
        expected: &["2 std::println"],
    },
    Case {
        ban: "std::println",
        source: "macro_rules! told { ($($a:expr),*) => { $(\nprintln!(\"{}\", $a);)* } }\npub fn run() { told!(); }",
        expected: &["2 std::println"],
    },
    Case {
        ban: "std::panic",
        source: "pub fn run(a: bool) { assert!(a); assert!(a, \"{}\", 1); }",
        expected: &[],
    },
    Case {
        ban: "std::assert",
        source: "pub fn run(a: bool) { assert!(a); }",
        expected: &["1 std::assert"],
    },
    Case {
        ban: "std::process::id",
        source: "pub fn run() { assert!(\nstd::process::id() > 1); }",
        expected: &["2 std::process::id"],
    },
    Case {
        ban: "std::option::Option",
        source: "pub fn run() -> bool { option_env!(\"A\").is_some() }",
        expected: &[],
    },
    Case {
        ban: "std::string",
        source: "use std::prelude::v1::*;\npub fn run() { String::new(); }",
        expected: &["2 std::string::String::new"],
    },
    Case {
        ban: "std::string",
        source: "fore::same! { use std::prelude::v1::*; pub fn run() {\nString::new(); } }",
        expected: &["2 std::string::String::new"],
    },
    Case {
        ban: "std::string",
        source: "pub fn run() { std::prelude::v1::String::new(); }",
        expected: &["1 std::string::String::new"],
    },
    Case {
        ban: "std::string",
        source: "pub fn run() { std::prelude::rust_2021::String::new(); }",
        expected: &["1 std::string::String::new"],
    },
    Case {
        ban: "std::io",
        source: "use std::io::prelude::*;\npub fn run(from: &mut impl Read) { let _ = Read::by_ref(from); }",
        expected: &["1 std::io::prelude"],
    },
    Case {
        ban: "std::cmp",
        source: "use std::cmp::Ordering::*;\npub fn run() -> std::cmp::Ordering { Less }",
        expected: &["1 std::cmp::Ordering", "2 std::cmp::Ordering"],
    },
    Case {
        ban: "std::process::Command",
        source: "use std::process::*;\npub fn run() { Command::new(\"a\"); fore::json!({ Command: 1 }); }",
        expected: &["2 std::process::Command::new", "2 std::process::Command"],
    },
    Case {
        ban: "std::process::Command",
        source: "use std::process::*;\npub fn run() { Command::new(\"a\"); }\npub fn go() {\nCommand::new(\"a\"); fore::json!(a as\n&mut Command, b as *const Command, &'a mut Command); }",
        expected: &[
            "2 std::process::Command::new",
            "4 std::process::Command::new",
            "5 std::process::Command",
        ],
    },
    Case {
        ban: "std::process::id",
        source: "pub fn run() { fore::json!(a < b && c >\n::std::process::id()); }",
        expected: &["2 std::process::id"],
    },
    Case {
        ban: "std::process::id",
        source: "pub fn run() { fore::json!(go(a[1] < 2, 3 >\n::std::process::id())); }",
        expected: &["2 std::process::id"],
    },
    Case {
        ban: "std::process::Command",
        source: "use std::process::*;\npub fn run() { fore::json!(fn a<Command: Far>() { Command::go() }); }",
        expected: &[],
    },
    Case {
        ban: "std::process::Command",
        source: "use std::process::*;\npub fn run() { fore::json!(fn a<Command: Far>() {});\nCommand::new(\"a\"); }",
        expected: &["3 std::process::Command::new"],
    },
    Case {
        ban: "std::any::Any::is",
        source: "pub fn run(a: &dyn std::any::Any) -> bool {\n<dyn std::any::Any>::is::<u8>(a) }",
        expected: &["2 std::any::Any::is"],
    },
    Case {
        ban: "std::any::Any",
        source: "pub fn run(a: &(dyn core::any::Any + Send)) -> bool {\n<dyn std::any::Any + Send>::is::<u8>(a) }",
        expected: &["1 std::any::Any", "2 std::any::Any::is"],
    },
    Case {
        ban: "std::marker::Send",
        source: "pub fn run(a: &(dyn std::any::Any + Send)) -> bool {\n<dyn std::any::Any + Send>::is::<u8>(a) }",
        expected: &["1 std::marker::Send", "2 std::marker::Send"],
    },
    Case {
        ban: "std::num::NonZero::new_unchecked",
        source: "pub fn run() { fore::json!(::core::num::NonZero::<u16>::new_unchecked(1)); }",
        expected: &["1 std::num::NonZero::new_unchecked"],
    },
    Case {
        ban: "std::process::Command",
        source: "pub fn run() { fore::json!(Vec::<\nstd::process::Command>::new()); }",
        expected: &["2 std::process::Command"],
    },
    Case {
        ban: "std::vec::Vec::new",
        source: "pub fn run() { fore::json!(\nVec::<std::process::Command>::new()); }",
        expected: &["2 std::vec::Vec::new"],
    },
    Case {
        ban: "std::mem::size_of",
        source: "pub fn run() { fore::json!(std::mem::size_of::<u8>()); }",
        expected: &["1 std::mem::size_of"],
    },
    Case {
        ban: "std::mem::size_of",
        source: "pub fn run() { fore::json!(std::mem::{size_of::<u8>, drop}); }",
        expected: &["1 std::mem::size_of"],
    },
    Case {
        ban: "std::fmt",
        source: "#[derive(Clone, PartialEq)] pub struct Near(u8);",
        expected: &[],
    },
    Case {
        ban: "std::env",
        source: "pub fn run() { fore::json!({ env: 1 }); }",
        expected: &[],
    },
    Case {
        ban: "std::format",
        source: "use fore::*;\npub fn run() { format::go(); }",
        expected: &[],
    },
    Case {
        ban: "std::env::var",
        source: "use std::*;\npub fn run() { let _ = env::var(\"A\"); fore::json!({ let env = 1; }); }",
        expected: &["2 std::env::var"],
    },
    Case {
        ban: "std::any::Any",
        source: "pub trait Near: std::any::Any {\ntype Msg; fn go(&self, msg: Self::Msg); }",
        expected: &["1 std::any::Any"],
    },
    Case {
        ban: "std::clone::Clone",
        source: "pub trait Near { fn go(); }\npub fn run<T: Near + Clone>() {\nT::go(); }",
        expected: &["2 std::clone::Clone"],
    },
    Case {
        ban: "std::iter::Iterator",
        source: "pub fn run<T: Iterator>(mut one: T) -> Option<u8> {\nT::next(&mut one); None }",
        expected: &["1 std::iter::Iterator"],
    },
    Case {
        ban: "std::clone::Clone::clone",
        source: "pub trait Near { fn go(); }\npub fn run<T: Near + Clone>(near: &T) {\nT::clone(near); }",
        expected: &["3 std::clone::Clone::clone"],
    },
    Case {
        ban: "std::process::Command::new",
        source: "pub trait Made { fn made() -> Self; }\nimpl Made for std::process::Command { fn made() -> Self {\nSelf::new(\"ls\") } }",
        expected: &["3 std::process::Command::new"],
    },
    Case {
        ban: "std::sync::Mutex::new",
        source: "mod prelude { pub use std::sync::Mutex; }\npub mod ask { use crate::prelude::*; fore::same! { pub struct Mutex; impl Mutex { pub fn new(_: u8) -> Self { Mutex } } }\npub fn run() { Mutex::new(1); } }",
        expected: &[],
    },
    Case {
        ban: "std::sync::Mutex::new",
        source: "mod prelude { pub use std::sync::Mutex; }\npub mod ask { use crate::prelude::*; fore::same! { pub mod low { pub struct Mutex; } }\npub fn run() { Mutex::new(1); } }",
        expected: &["3 std::sync::Mutex::new"],
    },
];

// DECISION: D105
#[test]
fn a_ban_speaks_where_the_name_is_written_and_nowhere_else() {
    for Case {
        ban,
        source,
        expected,
    } in CASES
    {
        assert_eq!(
            banned(&library(source), &[ban]),
            *expected,
            "{ban}: {source}"
        );
    }
}

#[test]
fn a_module_line_without_a_prelude_leaves_its_file_without_one() {
    let near = "use ::fore::owned::*;\npub fn run(_: String) {}\n";
    let library = "#[no_implicit_prelude] pub mod near;\npub fn run(_: String) {}\n";
    let consumer = compiled(&[("src/lib.rs", library), ("src/near.rs", near)]);
    let found = banned(&consumer, &["std::string::String"]);
    assert_eq!(found, ["2 std::string::String"]);
}

#[test]
fn a_name_that_one_build_takes_from_an_import_is_none_of_the_prelude_in_another() {
    let source = "pub mod fake { pub struct Option; pub fn read(_: &str) {} }\n\
         #[cfg(feature = \"a\")] use crate::fake::{Option, read};\n\
         pub fn go(_: Option) { self::read(\"a\") }\n";
    let consumer = written(&[("src/lib.rs", source)]);
    let none: [String; 0] = [];
    assert_eq!(banned(&consumer, &["std::option::Option"]), none);
}

const MACRO: &str = "fore::cfg_if! { if #[cfg(unix)] { macro_rules! made { () => { 1 } } } else { macro_rules! made { () => { 2 } } } }\n";

#[test]
fn a_macro_that_a_foreign_text_makes_is_known_below_it() {
    let calling = ("src/part.rs", "pub fn run() -> u8 { made!() }\n");
    let above = format!("{MACRO}pub mod part;\n");
    let beside = "#[macro_use] mod macros;\npub mod part;\n";
    compiled(&[("src/lib.rs", &above), calling]).passes();
    compiled(&[("src/lib.rs", beside), ("src/macros.rs", MACRO), calling]).passes();
    library(&format!("pub fn run() -> u8 {{ {MACRO} made!() }}\n")).passes();
}

#[test]
fn a_type_parameter_in_macro_text_is_a_name_of_that_text() {
    for text in [
        "fn a<T: Far>() { T::go() }",
        "fn #name<D>() -> Result<D::Ok, D::Error> { D::go() }",
        "impl<'a, K: Into<Vec<u8>>, const N: usize, V = u8> Far<K> for Near<V> { fn a() { K::go(); N::go(); V::go() } }",
        "pub trait Far<T> { fn a() { T::go() } }",
    ] {
        library(&format!("pub fn run() {{ fore::json!({text}); }}\n")).passes();
    }
    let compared = "pub fn run() { fore::json!(a < T, T::go() > 1); }\n";
    library(compared).fails("unresolved Rust name T::go");
}

#[test]
fn a_word_that_a_macro_is_given_in_a_function_hides_no_missing_name() {
    let source = "pub fn run() { Lost::new(); fore::json!(Lost); }\n";
    let consumer = written(&[("src/lib.rs", source)]);
    consumer.external("rust: [std, fore]");
    consumer.fails("unresolved Rust name Lost::new");
}

const OF_THE_LANGUAGE: &str = r#"extern crate alloc;
pub mod low { pub use std::fs; }
pub fn run() -> alloc::string::String {
let _ = crate::low::fs::read("a");
let _ = core::mem::size_of::<u8>();
let _ = std::mem::size_of::<u8>();
let _: Option<Vec<u8>> = None;
println!(); String::new() }
"#;

// DECISION: D105
#[test]
fn a_ban_of_a_whole_crate_holds_for_the_paths_that_write_its_name() {
    let banned = |path| {
        let consumer = library(OF_THE_LANGUAGE);
        consumer.external("rust: [std, core, alloc]");
        banned(&consumer, &[path])
    };
    assert_eq!(
        banned("std"),
        ["2 std::fs", "4 std::fs::read", "6 std::mem::size_of"]
    );
    assert_eq!(banned("core"), ["5 core::mem::size_of"]);
    assert_eq!(banned("alloc"), ["1 alloc", "3 alloc::string::String"]);
    let both = ["5 core::mem::size_of", "6 core::mem::size_of"];
    assert_eq!(banned("core::mem"), both);
}

#[test]
fn a_ban_holds_for_a_serde_callback_with_type_arguments() {
    for (callback, named) in [
        ("std::mem::size_of::<u64>", "std::mem::size_of"),
        ("<std::process::Command>::new", "std::process::Command::new"),
    ] {
        let source = format!(
            "#[derive(serde::Deserialize)] pub struct Value {{ #[serde(default = \"{callback}\")] x: usize }}"
        );
        let consumer = declared("[std, serde]", &source);
        let found = banned(&consumer, &["std::mem", "std::process"]);
        assert_eq!(found, [format!("1 {named}")], "{callback}");
    }
}
