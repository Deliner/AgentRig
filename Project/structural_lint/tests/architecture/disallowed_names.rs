use super::disallowed::banned;
use super::disallowed_crates::{beside_two_crates, compile_with_two_crates};
use super::rust;

const BEHIND_A_WILDCARD: [(&str, &str); 20] = [
    (
        "use std::process::*;\npub fn run() { use std::fmt::*; drop(ExitCode::SUCCESS) }",
        "2 ExitCode::SUCCESS",
    ),
    (
        "use std::process::*;\npub mod inner { use super::*;\n\
         pub fn run() { use std::fmt::*; drop(ExitCode::SUCCESS) } }",
        "3 ExitCode::SUCCESS",
    ),
    (
        "pub fn run() -> u32 { use std::process::*; {\nuse std::fs::*; id() } }",
        "2 id",
    ),
    ("use std::process::*;\npub fn run() -> u32 { id() }", "2 id"),
    (
        "use std::process::*;\npub fn run() -> fn() -> u32 { id }",
        "2 id",
    ),
    (
        "use std::process::*;\npub fn run() -> Vec<u32> { vec![id()] }",
        "2 id",
    ),
    (
        "use std::process::*;\npub fn run(code: ExitCode) { drop(code) }",
        "2 ExitCode",
    ),
    (
        "use std::process::*;\npub fn run() -> Option<ExitCode> { None }",
        "2 ExitCode",
    ),
    ("pub fn run() -> u32 {\nuse std::process::*; id() }", "2 id"),
    (
        "fn id() -> u8 { 1 }\npub fn run() -> u32 { id(); { use std::process::*; id() } }",
        "2 id",
    ),
    (
        "mod words { pub use std::process::*; }\nuse words::*;\npub fn run() -> u32 { id() }",
        "3 id",
    ),
    (
        "use std::process::*;\npub mod inner { use super::*;\npub fn run() -> u32 { id() } }",
        "3 id",
    ),
    (
        "pub enum Kind { One }\nuse Kind::*;\nuse std::process::*;\n\
         pub fn run() -> Kind { drop(ExitCode::SUCCESS); One }",
        "4 ExitCode::SUCCESS",
    ),
    (
        "use std::process::*;\npub enum Kind { One }\n\
         pub fn run() -> u32 { use Kind::*; drop(One); id() }",
        "3 id",
    ),
    (
        "pub enum Kind { One }\npub fn run() -> u32 { use Kind::*; use std::process::*; drop(One); id() }",
        "2 id",
    ),
    (
        "pub enum Kind { One }\npub fn run() -> u32 { use std::process::*; use Kind::*; drop(One); id() }",
        "2 id",
    ),
    (
        "use std::process::*;\npub fn run() -> String { format!(\"{id}\", id = id()) }",
        "2 id",
    ),
    (
        "pub fn run(id: u32) -> u32 { drop(id);\n{ use std::process::*; id() } }",
        "2 id",
    ),
    (
        "use std::process::*;\npub mod inner { pub fn run() -> u32 { use super::*; id() } }",
        "2 id",
    ),
    (
        "mod words { pub use std::process::*; }\npub fn run() -> u32 { use words::*; id() }",
        "2 id",
    ),
];
const TAKEN_ELSEWHERE: [&str; 29] = [
    "pub fn run() -> u32 { use std::process::*; let id = 1; id }",
    "pub fn run(id: u32) -> u32 { use std::fs::*; id }",
    "macro_rules! make { ($name:ident) => { pub fn $name() -> u32 { 1 } } }\n\
     pub mod words { make!(id); }\npub mod near { pub use super::words::*; }\n\
     pub fn run() -> u32 { use crate::a::near::*; id() }",
    "fn id() -> u32 { 1 }\npub fn run() -> u32 { id() }",
    "pub struct ExitCode;\npub fn run() -> ExitCode { ExitCode }",
    "pub fn run() -> u32 { let id = 1; id }",
    "pub fn run(id: u32) -> u32 { id }",
    "pub fn run() -> u32 { fn id() -> u32 { 1 } id() }",
    "pub fn run() -> u32 { use crate::b::*; id() }",
    "pub fn run<ExitCode>(code: ExitCode) -> ExitCode { code }",
    "pub fn run() -> u32 { (|id| id)(1) }",
    "pub fn run() -> u32 { match Some(1) { Some(id) => id, None => 2 } }",
    "macro_rules! id { () => { 1 } }\npub fn run() -> u32 { id!() }",
    "pub trait Kind { type ExitCode; } impl Kind for u8 { type ExitCode = u8; }",
    "pub fn run() { 'id: loop { break 'id; } }",
    "pub fn run<'id>(name: &'id u8) -> &'id u8 { name }",
    "pub enum Kind { ExitCode(u8), Exit }\nuse Kind::*;\npub fn run() -> Kind { ExitCode(1) }",
    "pub enum Kind { ExitCode(u8), Exit }\npub fn run() -> Kind { use Kind::*; ExitCode(1) }",
    "pub fn run() { enum Kind { ExitCode(u8), Exit } use Kind::*; drop([ExitCode(1), Exit]); }",
    "pub enum Kind { ExitCode(u8), Exit }\n\
     pub fn run(kind: Kind) -> bool { use Kind::*; matches!(kind, ExitCode(_)) }",
    "extern \"C\" { fn id() -> u32; }\npub fn run() -> u32 { unsafe { id() } }",
    "pub fn run() -> u32 { use std::process::*; extern \"C\" { fn id() -> u32; } unsafe { id() } }",
    "macro_rules! make { ($name:ident) => { fn $name() -> u32 { 1 } } }\nmake!(id);\n\
     pub fn run() -> u32 { id() }",
    "macro_rules! give { ($name:ident) => { let $name = 1; } }\n\
     pub fn run() -> u32 { give!(id); id }",
    "macro_rules! last { ($($x:expr),*) => {{ $( let id = $x; )* id }} }\n\
     pub fn run() -> u32 { last!(1) }",
    "macro_rules! made { (id) => { 1 } }\npub fn run() -> u32 { made!(id) }",
    "macro_rules! made { ($(id $x:expr),*) => { 1 } }\npub fn run() -> u32 { made!(id 2, id 3) }",
    "pub struct Near { pub id: u8 }\npub fn run() -> Vec<Near> { vec![Near { id: 1 }] }",
    "pub mod near { pub struct ExitCode; }\n\
     pub fn run() { use crate::a::near::*; let _: Option<ExitCode> = None; }",
];

fn banned_in_process(source: &str) -> Vec<String> {
    let consumer = rust(source);
    consumer.target("pub fn id() -> u32 { 1 }\n");
    consumer.compiles("src/lib.rs", &[]);
    banned(&consumer, &["std::process::id", "std::process::ExitCode"])
}

// DECISION: D105
#[test]
fn a_disallowed_name_that_a_wildcard_brings_is_found_where_it_is_used() {
    for (source, expected) in BEHIND_A_WILDCARD {
        let found = banned_in_process(&format!("{source}\n"));
        let expected = expected.replace(' ', " std::process::");
        assert_eq!(found, [expected], "{source}");
    }
}

// DECISION: D105
#[test]
fn a_name_taken_elsewhere_beside_a_wildcard_is_no_disallowed_one() {
    for source in TAKEN_ELSEWHERE {
        let source = format!("use std::process::*;\n{source}\n");
        let none: [String; 0] = [];
        assert_eq!(banned_in_process(&source), none, "{source}");
    }
}

const ITEMS: [(&str, &str); 7] = [
    ("fn id() -> u32 { 1 }", "id()"),
    ("const id: u32 = 1;", "id"),
    ("static id: u32 = 1;", "id"),
    (
        "pub struct ExitCode;",
        "{ let _: Option<ExitCode> = None; 1 }",
    ),
    (
        "pub enum ExitCode { One }",
        "{ let _: Option<ExitCode> = None; 1 }",
    ),
    (
        "pub union ExitCode { one: u8 }",
        "{ let _: Option<ExitCode> = None; 1 }",
    ),
    (
        "pub type ExitCode = u8;",
        "{ let _: Option<ExitCode> = None; 1 }",
    ),
];
const CALLS: [(&str, &str); 9] = [
    ("$name:ident", "make!(id);"),
    ("$name:ident", "make![id];"),
    ("$name:ident", "make! { id }"),
    ("$of:ty, $name:ident", "make!(u8, id);"),
    ("$of:ty; $name:ident", "make!(u8; id);"),
    ("named $name:ident", "make!(named id);"),
    ("static ref $name:ident", "make!(static ref id);"),
    ("let $name:ident", "make!(let id);"),
    ("let mut $name:ident", "make!(let mut id);"),
];

// DECISION: D105
#[test]
fn a_name_that_a_macro_makes_beside_a_wildcard_is_no_disallowed_one() {
    let mut sources = Vec::new();
    for (item, used) in ITEMS {
        let run = format!("pub fn run() -> u32 {{ {used} }}");
        let given = "macro_rules! same { ($($text:tt)*) => { $($text)* } }";
        sources.push(format!("{given}\nsame! {{ {item} }}\n{run}"));
        sources.push(format!(
            "macro_rules! make {{ () => {{ {item} }} }}\nmake!();\n{run}"
        ));
    }
    sources.push(
        "macro_rules! make { () => { pub trait ExitCode {} } }\nmake!();\npub fn run(_: &dyn ExitCode) {}"
            .to_owned(),
    );
    for (taken, call) in CALLS {
        let item = format!("macro_rules! make {{ ({taken}) => {{ fn $name() -> u32 {{ 1 }} }} }}");
        sources.push(format!("{item}\n{call}\npub fn run() -> u32 {{ id() }}"));
        let local = format!("macro_rules! make {{ ({taken}) => {{ let $name = || 1; }} }}");
        sources.push(format!("{local}\npub fn run() -> u32 {{ {call} id() }}"));
    }
    for source in sources {
        let source = format!("use std::process::*;\n{source}\n");
        let none: [String; 0] = [];
        assert_eq!(banned_in_process(&source), none, "{source}");
    }
}

const LEFT_AS_IT_WAS: [(&str, &[&str]); 5] = [
    ("show!(ID.max(1));\nid()", &["4 id"]),
    (
        "show!(ExitCode::SUCCESS);\ndrop(ExitCode::from(1)); 1",
        &["3 ExitCode::SUCCESS", "4 ExitCode::from"],
    ),
    ("drop(format!(\"{id}\", id = 1));\nid()", &["4 id"]),
    ("drop(vec![id]);\nid()", &["3 id", "4 id"]),
    ("matches!(id, _);\nid()", &["3 id", "4 id"]),
];

// DECISION: D105
#[test]
fn a_disallowed_name_is_found_in_a_macro_and_after_it() {
    for (body, expected) in LEFT_AS_IT_WAS {
        let source = format!(
            "use std::process::*;\n\
             macro_rules! id {{ () => {{ 1 }} }} macro_rules! show {{ ($x:expr) => {{ drop($x) }} }}\n\
             pub fn run() -> u32 {{ {body} }}\npub const ID: u8 = 1;\n"
        );
        let expected = expected.iter();
        let expected = expected.map(|name| name.replace(' ', " std::process::"));
        let expected = Vec::from_iter(expected);
        assert_eq!(banned_in_process(&source), expected, "{source}");
    }
}

const BY_THE_WAY_A_NAME_IS_WRITTEN: [(&str, &str, &[&str]); 41] = [
    (
        "std::fs::read",
        "mod near { pub use std::fs::read; }\nuse near::*;\npub fn run() -> bool { read(\"a\").is_ok() }",
        &["1 std::fs::read"],
    ),
    (
        "std::process::id",
        "use std::process::*;\npub fn run() { struct id { size: u8 } drop(id { size: 1 }.size);\nassert!(id() > 0); }",
        &["3 std::process::id"],
    ),
    (
        "std::collections::HashMap",
        "use std::collections::*;\npub fn run() -> u8 { struct HashMap<T> { one: T } impl HashMap<u8> { fn new() -> Self { Self { one: 1 } } }\nvec![HashMap::<u8>::new().one][0] }",
        &[],
    ),
    (
        "std::vec::Vec::new",
        "pub fn run() -> usize { use std::fmt::*; let _: Option<Error> = None;\nVec::<u8>::new().len() }",
        &["2 std::vec::Vec::new"],
    ),
    (
        "std::collections::HashMap",
        "use std::collections::*;\npub fn run() -> usize { use std::fmt::*; let _: Option<Error> = None;\nHashMap::<u8, u8>::new().len() }",
        &["3 std::collections::HashMap::new"],
    ),
    (
        "std::process::id",
        "pub fn run() -> u32 { extern crate std;\nuse std::process::id; id() }",
        &["2 std::process::id"],
    ),
    (
        "std::string::String::new",
        "pub fn run() -> u8 { struct String; impl String { fn new() -> u8 { 1 } } use String as Own;\nOwn::new() }",
        &[],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run(size: u8) -> u8 { match size { MAX => 1, _ => 2 } }",
        &["2 std::u8::MAX"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run(size: u8) -> u8 { match size { 1..=MAX => 1, _ => 2 } }",
        &["2 std::u8::MAX"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run(size: Option<u8>) -> u8 { if let Some(MAX) = size { 1 } else { 2 } }",
        &["2 std::u8::MAX"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub const MAX: u8 = 3;\npub fn run(size: u8) -> u8 { match size { MAX => MIN, _ => 2 } }",
        &[],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run(size: u8) -> u8 { const MAX: u8 = 3; match size { MAX => MIN, _ => 2 } }",
        &[],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub fn run<const MAX: u8>() -> u8 { MIN + MAX }",
        &[],
    ),
    (
        "std::process::id",
        "use std::process::*;\npub fn run(size: u32) -> u32 { match size { id @ 1..=5 => id, _ => 2 } }",
        &[],
    ),
    (
        "std::process::id",
        "use std::process::*;\npub fn run() -> u32 { struct id { size: u8 } drop(id { size: 1 }.size);\nid() }",
        &["3 std::process::id"],
    ),
    (
        "std::process::id",
        "pub fn run() -> u32 { extern crate std;\nstd::process::id() }",
        &["2 std::process::id"],
    ),
    (
        "std::process::id",
        "pub fn run() -> u32 { extern crate std as own;\nown::process::id() }",
        &["2 std::process::id"],
    ),
    (
        "std::process::id",
        "use std::process as std;\npub fn run() -> u32 { std::id() }",
        &["2 std::process::id"],
    ),
    (
        "std::process::id",
        "use std::*;\npub fn run() -> u32 { use std::fmt::*; process::id() }",
        &["2 std::process::id"],
    ),
    (
        "std::ptr::addr_of",
        "use std::*;\npub fn run(near: &u8) -> *const u8 { use std::fmt::*; ptr::addr_of!(*near) }",
        &["2 std::ptr::addr_of"],
    ),
    (
        "std::io::Write::flush",
        "pub fn run<W>() where W: std::io::Write + Default {\nlet _ = W::flush(&mut W::default()); }",
        &["2 std::io::Write::flush"],
    ),
    (
        "std::fs::read",
        "pub fn run() { use std::*;\nlet _ = fs::read(\"a\"); }",
        &["2 std::fs::read"],
    ),
    (
        "std::fs::read",
        "pub mod words { pub use std::*; }\n\
         pub fn run() { use crate::a::words::*;\nlet _ = fs::read(\"a\"); }",
        &["3 std::fs::read"],
    ),
    (
        "std::process::id",
        "extern crate std as own;\npub fn run() -> u32 { use own::process::*;\nid() }",
        &["3 std::process::id"],
    ),
    (
        "std::ops::RangeFrom",
        "use std::ops::*;\npub fn run() -> u8 { let found =\nRangeFrom { start: 1 }; found.start }",
        &["3 std::ops::RangeFrom"],
    ),
    (
        "std::num::Wrapping",
        "use std::num::*;\npub fn run() -> u8 {\nlet Wrapping(a) = std::num::Wrapping(1);\nWrapping(a).0 }",
        &["3 std::num::Wrapping", "4 std::num::Wrapping"],
    ),
    (
        "std::collections::HashMap",
        "use std::collections::*;\npub fn run() -> usize {\nHashMap::<u8, u8>::new().len() }",
        &["3 std::collections::HashMap::new"],
    ),
    (
        "std::io::Write::flush",
        "pub fn run<W: std::io::Write + Default>() {\nlet _ = W::flush(&mut W::default()); }",
        &["2 std::io::Write::flush"],
    ),
    (
        "std::string::String::new",
        "pub fn run() -> u8 { struct String; impl String { fn new() -> u8 { 1 } }\nString::new() }",
        &[],
    ),
    (
        "std::fs::File",
        "pub mod near { pub fn File() -> u8 { 1 } }\n\
         pub fn run() -> u8 { use crate::a::near::*; use std::fs::*;\n\
         let found: Option<File> = None;\ndrop(found); File() }",
        &["3 std::fs::File"],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\npub fn File() -> u8 { 1 }\npub fn run(_: Option<File>) {}",
        &["3 std::fs::File"],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\npub fn run() -> u8 { fn File() -> u8 { 1 }\n\
         let found: Option<File> = None; drop(found);\nFile() }",
        &["3 std::fs::File"],
    ),
    (
        "std::ptr::addr_of",
        "pub mod one { use std::ptr::addr_of;\npub mod inner { use super::*;\n\
         pub fn run(near: &u8) -> *const u8 { addr_of!(*near) } } }",
        &["1 std::ptr::addr_of"],
    ),
    (
        "std::ptr::addr_of",
        "pub mod one { use std::ptr::addr_of;\npub mod inner { use super::addr_of;\n\
         pub fn run(near: &u8) -> *const u8 { addr_of!(*near) } } }",
        &["1 std::ptr::addr_of"],
    ),
    (
        "std::fs::File",
        "use std::fs::*;\npub fn run() -> u8 { struct File(u8);\nFile(1).0 }",
        &[],
    ),
    (
        "std::fs::read",
        "use std::fs::*;\npub fn run() -> bool { enum Kind { One } use Kind::*;\ndrop(One); read(\"a\").is_ok() }",
        &["3 std::fs::read"],
    ),
    (
        "std::process::Command::new",
        "pub fn run() {\ndrop(<std::process::Command>::new(\"a\")); }",
        &["2 std::process::Command::new"],
    ),
    (
        "std::process::Command",
        "use std::process::*;\npub fn run() { drop(<Command>::new(\"a\")); }",
        &["2 std::process::Command::new"],
    ),
    (
        "std::convert::From::from",
        "pub fn run() -> String {\n<String as std::convert::From<&str>>::from(\"a\") }",
        &["2 std::convert::From::from"],
    ),
    (
        "std::fs::File",
        "pub fn run() -> bool {\n<Option<std::fs::File>>::is_none(&None) }",
        &["2 std::fs::File"],
    ),
    (
        "std::fs::File",
        "pub fn run() -> usize {\n<[std::fs::File]>::len(&[]) }",
        &["2 std::fs::File"],
    ),
];

// DECISION: D105
#[test]
fn a_disallowed_name_is_known_by_the_place_that_gives_it() {
    for (path, source, expected) in BY_THE_WAY_A_NAME_IS_WRITTEN {
        let consumer = rust(&format!("{source}\n"));
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(banned(&consumer, &[path]), expected, "{source}");
    }
}

// DECISION: D105
#[test]
fn a_name_that_two_wildcards_of_the_root_bring_is_judged_there() {
    let consumer = rust("");
    let source = "mod near { pub use std::fs::read; }\nuse near::*;\nuse std::fs::*;\n\
         pub fn run() -> bool { read(\"a\").is_ok() }\npub mod a;\npub mod b;\n";
    consumer.write("src/lib.rs", source);
    consumer.compiles("src/lib.rs", &[]);
    let found = banned(&consumer, &["std::fs::read"]);
    assert_eq!(found, ["1 std::fs::read", "4 std::fs::read"]);
}

// DECISION: D105
#[test]
fn a_name_behind_a_wildcard_is_no_part_of_a_disallowed_module() {
    let consumer = rust("use std::fs::*;\nuse std::process::*;\npub fn run() -> u32 { id() }\n");
    consumer.compiles("src/lib.rs", &[]);
    let found = banned(&consumer, &["std::fs", "std::process::id"]);
    assert_eq!(found, ["1 std::fs", "3 std::process::id"]);
}

// DECISION: D105
#[test]
fn a_ban_of_a_whole_local_crate_tells_a_use_once() {
    let source = "pub fn run() { far::go(); }\n";
    let far = "mod low { pub fn go() {} }\npub use low::go;\n";
    let consumer = beside_two_crates(source, "", far);
    consumer.external("rust: [std, far]");
    compile_with_two_crates(&consumer);
    assert_eq!(banned(&consumer, &["far"]).len(), 1);
}
