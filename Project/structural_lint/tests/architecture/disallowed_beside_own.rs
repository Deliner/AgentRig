use super::disallowed::banned;
use super::{declared, rust};

const NOW: &str = "std::time::Instant::now";
const ID: &str = "std::process::id";
const NEW: &str = "std::vec::Vec::new";
const OPEN: &str = "std::fs::File::open";
const MAX: &str = "std::u8::MAX";
const ARC: &str = "std::sync::Arc::new";
const FILE: &str = "std::fs::File";

const IN_SOME_BUILDS: [(&str, &str, &[usize]); 31] = [
    (
        "std::mem::drop",
        "pub mod near { #[cfg(windows)] pub mod std { pub mod mem { pub fn drop(_: u8) {} } } }\n\
         pub mod far { pub mod std { pub mod mem { pub fn drop(_: u8) {} } } }\n\
         #[cfg(not(windows))] use self::far::std;\npub fn run() { use self::near::*; std::mem::drop(1) }",
        &[],
    ),
    (
        "std::mem::drop",
        "pub mod own { pub mod std { pub mod mem { pub fn drop(_: u8) {} } } }\n#[cfg(windows)] use self::own::std;\n\
         pub fn run() { #[cfg(not(windows))] use std;\nstd::mem::drop(1) }",
        &[4],
    ),
    (
        "std::collections::hash_map::new",
        "pub mod own { pub mod hash_map { pub fn new() {} } }\n#[cfg(windows)] use std::collections::*;\n\
         #[cfg(not(windows))] use self::own::*;\npub fn run() { #[cfg(windows)] use self::own::*;\nhash_map::new() }",
        &[],
    ),
    (
        "std::collections::hash_map::RandomState::new",
        "pub mod own { pub mod hash_map { pub struct RandomState; } }\n\
         pub fn run() { use crate::a::own::*; { use std::collections::*;\n\
         #[cfg(windows)] use std::collections::hash_map;\n\
         let _ = hash_map::RandomState::new(); } }",
        &[4],
    ),
    (
        ARC,
        "pub fn run() { #[cfg(windows)] use crate::b as sync; #[cfg(not(windows))] use std::sync;\n\
         drop(sync::Arc::new(1)); }",
        &[2],
    ),
    (
        NOW,
        "use std::time::*;\n#[cfg(windows)] pub struct Instant;\n\
         #[cfg(windows)] impl Instant { pub fn now() {} }\npub fn run() { let _ = Instant::now(); }",
        &[4],
    ),
    (
        NOW,
        "pub mod low { pub struct Instant; impl Instant { pub fn now() {} } }\n\
         #[cfg(unix)] use std::time::*;\n#[cfg(not(unix))] use self::low::*;\n\
         pub fn run() { let _ = Instant::now(); }",
        &[4],
    ),
    (
        FILE,
        "#[cfg(unix)] use std::fs::*;\n#[cfg(not(unix))] pub struct File;\n\
         #[cfg(not(unix))] impl File { pub fn one() {} }\n#[cfg(unix)] pub fn run(_: File) {}",
        &[4],
    ),
    (
        NOW,
        "use std::time::Instant;\npub fn run() { #[cfg(windows)] struct Instant;\n\
         let _ = Instant::now(); }",
        &[3],
    ),
    (
        NOW,
        "pub fn run() { #[cfg(unix)] use std::time::Instant;\n\
         #[cfg(windows)] type Instant = u8;\nlet _ = Instant::now(); }",
        &[3],
    ),
    (
        NOW,
        "use std::time::*;\npub fn run() { #[cfg(windows)] struct Instant;\n\
         let _ = Instant::now(); }",
        &[3],
    ),
    (
        NOW,
        "use std::time::Instant;\npub fn run() { struct Instant; impl Instant { fn now() {} }\n\
         let _ = Instant::now(); }\npub fn far(_: Instant) {}",
        &[],
    ),
    (
        ID,
        "use std::process::*;\npub fn run() -> u32 { #[cfg(windows)] fn id() -> u32 { 1 }\nid() }",
        &[3],
    ),
    (
        ID,
        "use std::process::*;\n#[cfg(windows)] fn id() -> u32 { 1 }\npub fn run() -> u32 { id() }",
        &[3],
    ),
    (
        ID,
        "use std::process::*;\npub fn run() -> u32 { #[cfg(windows)] use crate::b::value as id;\nid() }",
        &[3],
    ),
    (
        ID,
        "use std::process::*;\npub fn run() -> u32 { fn id() -> u32 { 1 }\nid() }",
        &[],
    ),
    (
        MAX,
        "pub fn run() -> u8 { use std::u8::*; #[cfg(windows)] const MAX: u8 = 1;\nMAX }",
        &[2],
    ),
    (
        NEW,
        "pub fn run() -> usize { #[cfg(windows)] struct Vec;\n\
         let all: std::vec::Vec<u8> = Vec::new(); all.len() }",
        &[2],
    ),
    (
        NEW,
        "#[cfg(windows)] struct Vec;\npub fn run() -> usize {\n\
         let all: std::vec::Vec<u8> = Vec::new(); all.len() }",
        &[3],
    ),
    (
        NEW,
        "#[cfg(windows)] use crate::b::Held as Vec;\npub fn run() -> usize {\n\
         let all: std::vec::Vec<u8> = Vec::new(); all.len() }",
        &[3],
    ),
    (
        NEW,
        "struct Vec;\nimpl Vec { fn new() -> u8 { 1 } }\npub fn run() -> u8 {\nVec::new() }",
        &[],
    ),
    (
        OPEN,
        "use std::fs::File;\npub fn run() { #[cfg(windows)] use crate::b::Held as File;\n\
         let _ = File::open(\"a\"); }",
        &[3],
    ),
    (
        OPEN,
        "pub struct File;\nimpl File { pub fn open(_: &str) {} }\n\
         pub fn run() { #[cfg(unix)] use std::fs::File;\nlet _ = File::open(\"a\"); }",
        &[4],
    ),
    (
        ID,
        "#[cfg(windows)] mod std { pub mod process { pub fn id() -> u32 { 1 } } }\npub fn run() -> u32 { std::process::id() }",
        &[2],
    ),
    (
        ID,
        "#[cfg(windows)] mod std { pub mod process { pub fn id() -> u32 { 1 } } }\nuse std::process::id;\n\
         pub fn run() -> u32 { id() }",
        &[2],
    ),
    (
        ID,
        "mod std { pub mod process { pub fn id() -> u32 { 1 } } }\npub fn run() -> u32 { std::process::id() }",
        &[],
    ),
    (
        ID,
        "use std::process::*;\npub mod low { pub fn id() -> u32 { 1 } }\n\
         pub fn run() -> u32 { #[cfg(windows)] use self::low::*; use std::fmt::*;\nid() }",
        &[4],
    ),
    (
        OPEN,
        "use std::fs::*;\npub fn run() { #[cfg(windows)] struct File; #[cfg(not(windows))] struct File;\n\
         impl File { fn open(_: &str) {} }\nFile::open(\"a\"); }",
        &[],
    ),
    (
        FILE,
        "pub fn run() { use std::fs::*;\n#[cfg(windows)] struct File;\n\
         #[cfg(windows)] impl File { fn one() {} }\n#[cfg(windows)] File::one();\n\
         #[cfg(not(windows))] let _: Option<File> = None; }",
        &[5],
    ),
    (
        ID,
        "pub fn run() -> u32 { use std::process::*;\n#[cfg(windows)] fn id() -> u32 { 1 }\n\
         #[cfg(windows)] return id();\n#[cfg(not(windows))] return id(); }",
        &[4],
    ),
    (
        ID,
        "use std::process::*;\npub mod low { #[cfg(windows)] pub fn id() -> u32 { 1 } }\n\
         pub mod far { pub fn id() -> u32 { 2 } }\npub fn run() -> u32 {\n\
         #[cfg(windows)] use self::low::*; #[cfg(not(windows))] use self::far::*;\nid() }",
        &[],
    ),
];

// DECISION: D105
#[test]
fn an_own_name_of_some_builds_hides_no_disallowed_one() {
    for (path, source, lines) in IN_SOME_BUILDS {
        let consumer = rust(&format!("{source}\n"));
        consumer.target("pub struct Held;\npub fn value() -> u32 { 1 }\n");
        consumer.compiles("src/lib.rs", &[]);
        let expected = lines.iter().map(|line| format!("{line} {path}"));
        let expected = Vec::from_iter(expected);
        assert_eq!(banned(&consumer, &[path]), expected, "{source}");
    }
}

const GIVEN_BY_TWO_CRATES: [(&str, usize); 6] = [
    (
        "#[cfg(windows)] use alloc::vec::Vec;\npub fn run() -> usize { Vec::from([1, 2]).len() }",
        2,
    ),
    (
        "pub fn run() -> usize { #[cfg(windows)] use alloc::vec::Vec;\nVec::from([1, 2]).len() }",
        2,
    ),
    (
        "#[cfg(windows)] use alloc::vec::Vec;\npub fn run() { assert_eq!(Vec::from([1]).len(), 1) }",
        2,
    ),
    (
        "#[cfg(unix)] use alloc::vec::Vec;\n\
         pub fn run() -> usize { use crate::b::*; value(); Vec::from([1, 2]).len() }",
        2,
    ),
    (
        "#[cfg(unix)] use alloc::vec::Vec;\npub enum Kind { One }\n\
         pub fn run() -> usize { use self::Kind::*; use crate::b::*; drop(One); value();\n\
         Vec::from([1, 2]).len() }",
        4,
    ),
    (
        "#[cfg(unix)] use alloc::vec::Vec;\npub enum Kind { One }\npub mod inner { use super::*;\n\
         pub fn run() -> usize { use self::Kind::*; use crate::b::*; drop(One); value();\n\
         Vec::from([1, 2]).len() } }",
        5,
    ),
];

// DECISION: D105
#[test]
fn a_prelude_name_imported_in_some_builds_is_judged_by_either_crate() {
    let paths = ["alloc", "std"].map(|owner| format!("{owner}::vec::Vec::from"));
    for (source, line) in GIVEN_BY_TWO_CRATES {
        let consumer = declared("[std, alloc]", &format!("{source}\n"));
        consumer.write(
            "src/lib.rs",
            "extern crate alloc;\npub mod a;\npub mod b;\n",
        );
        consumer.target(
            "macro_rules! made { ($name:ident) => { pub const $name: u8 = 1; } }\n\
             made!(LEVEL);\npub fn value() {}\n",
        );
        consumer.compiles("src/lib.rs", &[]);
        let [alloc, std] = &paths;
        let expected = [format!("{line} {alloc}")];
        assert_eq!(banned(&consumer, &[alloc, std]), expected, "{source}");
    }
}

// DECISION: D105
#[test]
fn a_crate_named_std_in_some_builds_is_judged_beside_std() {
    let source = "pub fn run(value: [u8; 2]) { std::mem::forget(value) }\nuse std::mem;\n\
         pub fn far(value: [u8; 2]) { mem::forget(value) }\n";
    let consumer = declared("[std, core]", source);
    consumer.write(
        "src/lib.rs",
        "#[cfg(windows)]\nextern crate core as std;\npub mod a;\npub mod b;\nuse std::mem;\n\
         pub fn run(value: [u8; 2]) { mem::forget(value) }\n",
    );
    consumer.compiles("src/lib.rs", &[]);
    let found = banned(&consumer, &["core::mem::forget", "std::mem::forget"]);
    assert_eq!(
        found,
        [1, 3, 6].map(|line| format!("{line} core::mem::forget"))
    );
}

// DECISION: D105
#[test]
fn a_macro_of_a_crate_that_builds_name_apart_is_judged_by_either() {
    let source = "pub fn run() { #[cfg(unix)] use std as own; #[cfg(windows)] use core as own;\n\
         own::panic!() }\n";
    let consumer = declared("[std, core]", source);
    consumer.compiles("src/lib.rs", &[]);
    let found = banned(&consumer, &["core::panic", "std::panic"]);
    assert_eq!(found, ["2 core::panic"]);
}

const AMONG_ARGUMENTS: [(&str, &[usize]); 11] = [
    ("pub fn run(_: Held<MAX>) {}", &[3]),
    ("pub fn run() { let _: Held<MAX> = Held; }", &[3]),
    (
        "impl<const MAX: u8> Held<MAX> { pub fn run() -> u8 { MAX } }",
        &[],
    ),
    ("pub fn run<const MAX: u8>(_: Held<MAX>) {}", &[]),
    (
        "impl Held<1> { pub fn run<const MAX: u8>() -> Held<MAX> { Held } }",
        &[],
    ),
    ("pub const MAX: u8 = 1; pub fn run(_: Held<MAX>) {}", &[]),
    (
        "pub mod words { pub const MAX: u8 = 1; } use words::MAX; pub fn run(_: Held<MAX>) {}",
        &[],
    ),
    (
        "pub fn run() { const MAX: u8 = 1; { let _: Held<MAX> = Held; } }",
        &[],
    ),
    (
        "pub fn near() -> u8 { const MAX: u8 = 1; MAX }\npub fn run(_: Held<MAX>) {}",
        &[4],
    ),
    (
        "macro_rules! made { () => { pub const MAX: u8 = 1; } }\nmade!();\npub fn run(_: Held<MAX>) {}",
        &[],
    ),
    (
        "pub const MAX: u8 = 1; fn one<const LEVEL: u8>() {} pub fn run() { one::<MAX>() }",
        &[],
    ),
];

// DECISION: D105
#[test]
fn a_constant_among_type_arguments_is_judged_by_what_gives_it() {
    for (source, lines) in AMONG_ARGUMENTS {
        let source = format!("use std::u8::*;\npub struct Held<const LEVEL: u8>;\n{source}\n");
        let consumer = rust(&source);
        consumer.compiles("src/lib.rs", &[]);
        let expected = lines.iter().map(|line| format!("{line} {MAX}"));
        let expected = Vec::from_iter(expected);
        assert_eq!(banned(&consumer, &[MAX]), expected, "{source}");
    }
}

const ZEROED: &str = "alloc::alloc::alloc_zeroed";
const NAMED_AS_ITS_CRATE: [&str; 8] = [
    "use alloc::alloc;\npub unsafe fn run(layout: Layout) { use alloc::alloc_zeroed; alloc_zeroed(layout); }",
    "use alloc::alloc;\npub unsafe fn run(layout: Layout) { use alloc::*; alloc_zeroed(layout); }",
    "use alloc::alloc;\npub unsafe fn run(layout: Layout) { alloc::alloc_zeroed(layout); }",
    "\npub unsafe fn run(layout: Layout) { use alloc::alloc; alloc::alloc_zeroed(layout); }",
    "use alloc::alloc::{self};\npub unsafe fn run(layout: Layout) { alloc::alloc_zeroed(layout); }",
    "use alloc::{alloc};\npub unsafe fn run(layout: Layout) { alloc::alloc_zeroed(layout); }",
    "use alloc::alloc::alloc;\npub unsafe fn run(layout: Layout) { alloc(layout); alloc::alloc::alloc_zeroed(layout); }",
    "\nuse alloc::alloc::{alloc, alloc_zeroed};\npub unsafe fn run(layout: Layout) { alloc(layout); alloc_zeroed(layout); }",
];

// DECISION: D105
#[test]
fn a_module_named_as_its_crate_takes_the_place_of_the_crate() {
    for source in NAMED_AS_ITS_CRATE {
        let source = format!("{source}\npub type Layout = std::alloc::Layout;\n");
        let consumer = declared("[std, alloc]", &source);
        let library = "extern crate alloc;\npub mod a;\npub mod b;\n";
        consumer.write("src/lib.rs", library);
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["alloc::alloc_zeroed", ZEROED]);
        assert_eq!(found, [format!("2 {ZEROED}")], "{source}");
    }
}

// DECISION: D105
#[test]
fn a_crate_is_told_from_a_module_of_its_name_that_names_another_crate() {
    let source = "pub fn run() -> usize { ::core::alloc::Layout::new::<u8>().size() }\n";
    let consumer = declared("[std, core, alloc]", source);
    let library = "pub mod a;\npub mod b;\npub mod core { extern crate alloc;\n\
         pub fn one() -> alloc::vec::Vec<u8> { alloc::vec::Vec::new() } }\n";
    consumer.write("src/lib.rs", library);
    consumer.compiles("src/lib.rs", &[]);
    let found = banned(&consumer, &["core::alloc"]);
    assert_eq!(found, ["1 core::alloc::Layout::new"]);
}

const BESIDE_THE_VARIANTS: [(&str, &str, &[&str]); 11] = [
    (
        "std::fs::read",
        "pub mod near { pub use std::fs::read; }\nuse self::near::*;\nuse std::fs::*;\n\
         pub fn run() -> bool { read(\"a\").is_ok() }\npub fn far(_: File) {}",
        &["1 std::fs::read", "4 std::fs::read"],
    ),
    (
        "std::cmp::Ordering",
        "pub fn run(size: u32) -> bool {\nuse std::cmp::Ordering::{self, *};\n\
         let size = u64::from(size);\nsize.cmp(&1) == Equal }",
        &["2 std::cmp::Ordering"],
    ),
    (
        "std::cmp",
        "pub fn run(size: u32) -> bool {\nuse std::cmp::Ordering::{self, *};\n\
         let size = u64::from(size);\nsize.cmp(&1) == Equal }",
        &["2 std::cmp::Ordering"],
    ),
    (
        "std::cmp::Ordering",
        "pub fn run(size: usize) -> bool {\nuse std::cmp::Ordering::*;\n\
         let name = String::from(\"a\");\n(name.len() + Vec::<u8>::new().len()).cmp(&size) == Equal }",
        &["2 std::cmp::Ordering"],
    ),
    (
        "std::fs",
        "pub fn run(size: u32) -> u64 {\nuse std::fs::*;\nlet _ = read(\"a\");\nu64::from(size) }",
        &["2 std::fs"],
    ),
    (
        "std::fs::read",
        "pub fn run(size: u32) -> u64 {\nuse std::fs::*;\nlet _ = read(\"a\");\nu64::from(size) }",
        &["3 std::fs::read"],
    ),
    (
        "std::fs",
        "pub mod low { pub fn read(_: &str) {} }\npub fn run() {\nuse std::*;\n\
         #[cfg(windows)] use self::low as fs;\nlet _ = fs::read(\"a\"); }",
        &["5 std::fs::read"],
    ),
    (
        "std::fs",
        "pub fn run() {\nuse std::fs::*;\n#[cfg(windows)] struct File;\n\
         #[cfg(windows)] impl File { fn open(_: &str) {} }\nlet _ = File::open(\"a\"); }",
        &["2 std::fs"],
    ),
    (
        "std::process::id",
        "pub mod id { pub fn one() -> u8 { 1 } }\npub fn run() -> u8 {\nuse std::process::*;\nid::one() }",
        &[],
    ),
    (
        "std::fs",
        "pub fn fs() {}\npub fn run() {\nuse std::*;\nlet _ = fs::read(\"a\"); }",
        &["4 std::fs::read"],
    ),
    (
        "std::string",
        "use std::io::prelude::*;\npub fn run(size: usize) -> bool {\nuse std::cmp::Ordering::*;\n\
         String::new().len().cmp(&size) == Equal }",
        &["4 std::string::String::new"],
    ),
];

// DECISION: D105
#[test]
fn a_ban_on_a_whole_place_speaks_at_its_wildcard_and_not_at_each_name_below() {
    for (path, source, expected) in BESIDE_THE_VARIANTS {
        let consumer = rust(&format!("{source}\n"));
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(banned(&consumer, &[path]), expected, "{source}");
    }
}

const MADE_ELSEWHERE: [(&str, &str); 5] = [
    (
        "use std::fs::*;\nmacro_rules! made { () => { fn read(_: &str) -> u8 { 1 } } }\n\
         include!(\"made.rs\");\npub fn run() -> u8 { read(\"a\") }",
        "",
    ),
    (
        "use std::fs::*;\nmacro_rules! made { ($name:ident) => { fn $name(_: &str) -> u8 { 1 } } }\n\
         include!(\"made.rs\");\npub fn run() -> u8 { read(\"a\") }",
        "",
    ),
    (
        "use std::fs::*;\nuse crate::b::*;\npub fn run() -> u8 { Low::new() }",
        "macro_rules! made { ($name:ident) => { pub struct $name; impl $name { pub fn new() -> u8 { 1 } } } }\n\
         made!(Low);\n",
    ),
    (
        "use std::fs::*;\npub fn run() -> u8 { use crate::b::*;\nFile::one() }",
        "macro_rules! made { ($name:ident) => { pub struct $name; impl $name { pub fn one() -> u8 { 1 } } } }\n\
         made!(File);\n",
    ),
    (
        "use std::fs::*;\npub fn run() { use crate::b::Other::*; let _ = read(1); }",
        "mod low { pub enum Kind { read(u8), Near } }\npub use low::Kind as Other;\n",
    ),
];

// DECISION: D105
#[test]
fn a_name_that_another_file_makes_is_no_disallowed_one() {
    for (source, target) in MADE_ELSEWHERE {
        let consumer = rust(&format!("{source}\n"));
        consumer.target(target);
        let included = source.contains("include!");
        if included {
            let handed = match source.contains("$name") {
                true => "read",
                false => "",
            };
            consumer.write("src/a/made.rs", &format!("made!({handed});\n"));
            consumer.contract("src/a");
        }
        consumer.compiles("src/lib.rs", &[]);
        let paths = ["std::fs::read", "std::fs::File", "std::fs::Low::new"];
        let found = banned(&consumer, &paths);
        assert_eq!(found, [""; 0], "{source}");
    }
}

// DECISION: D105
#[test]
fn an_included_file_makes_only_the_names_of_the_macro_that_it_calls() {
    let source = "use std::fs::*;\nmacro_rules! far { () => { fn read() {} } }\n\
         macro_rules! made { () => { fn near() {} } }\ninclude!(\"made.rs\");\n\
         pub fn run() -> bool { read(\"a\").is_ok() }\n";
    let consumer = rust(source);
    consumer.write("src/a/made.rs", "made!();\n");
    consumer.contract("src/a");
    consumer.compiles("src/lib.rs", &[]);
    assert_eq!(banned(&consumer, &["std::fs::read"]), ["5 std::fs::read"]);
}
