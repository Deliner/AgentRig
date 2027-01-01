use super::project::{compiled, library, written};
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::rust;

const ID: &str = "std::process::id";
const UNIX: &str = "#[cfg(unix)] pub fn run() -> u32 { std::process::id() }\n";
const ALWAYS: &str = "pub fn run() -> u32 { std::process::id() }\n";
const CONDITIONS: [(&str, &str); 14] = [
    (
        "pub fn run() -> u32 { cfg_select! { unix => unsafe { 1 } windows => std::process::id(), _ => 0, } }\npub mod part;\n",
        "",
    ),
    (
        "pub fn run() -> u32 { cfg_select! { unix => if true { 1 } else { 2 } windows => match 1 { one => one }.max(2), target_os = \"none\" => loop { break 1 } _ => std::process::id(), } }\npub mod part;\n",
        "",
    ),
    (
        "macro_rules! same { ($one:item) => { $one } }\nsame! { pub mod part; }\n",
        UNIX,
    ),
    ("include!(\"part.rs\");\n", UNIX),
    ("#[cfg(target_family = \"windows\")] mod part;\n", ALWAYS),
    (
        "#[cfg(any(windows, target_os = \"none\"))] mod part;\n",
        ALWAYS,
    ),
    (
        "macro_rules! cases { ($($name:ident),*) => { $( #[test] fn $name() { std::process::id(); } )* } }\ncases!(one);\npub mod part;\n",
        "",
    ),
    (
        "cfg_select! { unix => { pub fn run() -> u32 { std::process::id() } } _ => { pub fn run() -> u32 { 1 } } }\npub mod part;\n",
        "",
    ),
    (
        "pub fn run() -> u32 { cfg_select! { windows => std::process::id(), target_os = \"none\" => 1, _ => 2 } }\npub mod part;\n",
        "",
    ),
    (
        "cfg_select! { windows => { pub fn run() {} } target_os = \"none\" => { pub fn run() { std::process::id(); } } _ => {} }\npub mod part;\n",
        "",
    ),
    (
        "#[cfg(all(target_os = \"linux\", target_arch = \"wasm32\"))] mod part;\n",
        ALWAYS,
    ),
    (
        "pub fn run() -> fn(u32, u32) -> u32 { cfg_select! { unix => |a, b| a + b, windows => |a, b| a + b + std::process::id(), _ => |a, _| a } }\npub mod part;\n",
        "",
    ),
    (
        "pub fn run() -> u32 { cfg_select! { /* one */ windows => { 1 } /* two */ , unix => { 2 }, /* three */ _ /* four */ => std::process::id(), } }\npub mod part;\n",
        "",
    ),
    (
        "macro_rules! when { ($on:meta, $one:item) => { #[cfg($on)] $one } } when!(feature = \"fast\", pub fn run() -> u32 { std::process::id() });\npub mod part;\n",
        "",
    ),
];

// DECISION: D304
#[test]
fn a_condition_is_met_wherever_it_is_written() {
    for (library, part) in CONDITIONS {
        let consumer = compiled(&[("src/lib.rs", library), ("src/part.rs", part)]);
        assert_eq!(
            banned(&consumer, &[ID]),
            ["1 std::process::id"],
            "{library}"
        );
    }
}

#[test]
fn a_module_whose_file_depends_on_the_build_is_read_in_every_file() {
    let library = "#[cfg_attr(unix, path = \"one.rs\")]\n#[cfg_attr(windows, path = \"two.rs\")]\n\
         mod part;\npub fn run() -> u32 { part::run() }\n";
    let files = [
        ("src/lib.rs", library),
        ("src/one.rs", ALWAYS),
        ("src/two.rs", ALWAYS),
    ];
    let found = banned(&compiled(&files), &[ID]);
    assert_eq!(found, ["1 std::process::id", "1 std::process::id"]);
}

#[test]
fn a_macro_called_under_a_condition_in_a_function_is_read_in_its_builds_only() {
    let own = "#[cfg(unix)] use std::process as own;\n\
               #[cfg(not(unix))] mod own { pub fn id() -> u32 { 1 } }\n\
               macro_rules! same { ($($one:tt)*) => { $($one)* } }\n";
    for body in [
        "#[cfg(not(unix))] println!(\"{}\", own::id());",
        "#[cfg(not(unix))] assert!(own::id() > 1);",
        "#[cfg(not(unix))] same! { own::id(); }",
        "let mut one = 1; #[cfg(not(unix))] { one = own::id(); } let _ = one;",
    ] {
        let source = format!("{own}pub fn run() {{ {body} }}\n");
        let none: [String; 0] = [];
        assert_eq!(banned(&library(&source), &[ID]), none, "{source}");
    }
}

#[test]
fn a_build_pairs_an_environment_with_a_system_that_has_it() {
    for (system, environment) in [
        ("target_os = \"linux\"", "target_env = \"musl\""),
        ("target_os = \"windows\"", "target_env = \"msvc\""),
        ("target_os = \"wasi\"", "target_env = \"p2\""),
        ("not(target_os = \"linux\")", "target_env = \"sgx\""),
        ("target_os = \"ios\"", "target_env = \"macabi\""),
    ] {
        library(&format!(
            "#[cfg({system})] mod own {{ pub fn go() {{}} }}\n\
             #[cfg({environment})] pub fn run() {{ own::go(); }}\n"
        ))
        .passes();
    }
}

#[test]
fn a_build_that_lacks_one_name_keeps_its_other_answers() {
    for [one, two] in [
        ["unix", "windows"],
        ["target_endian = \"little\"", "target_endian = \"big\""],
        [
            "target_pointer_width = \"64\"",
            "target_pointer_width = \"32\"",
        ],
    ] {
        let source = format!(
            "#[cfg(feature = \"near\")] mod own {{ pub fn read(_: &str) {{}} }}\n\
             #[cfg(not(feature = \"near\"))] use std::fs as own;\n\
             #[cfg({one})] mod part {{ pub fn go() {{}} }}\n\
             #[cfg({two})] mod part {{ pub fn go() {{}} }}\n\
             pub fn run() {{ let _ = own::read(\"a\"); part::go(); }}\n"
        );
        let found = banned(&library(&source), &["std::fs::read"]);
        assert_eq!(found, ["5 std::fs::read"], "{source}");
    }
}

#[test]
fn a_line_that_only_a_build_without_a_name_reads_is_judged() {
    let source = "#[cfg(feature = \"one\")] use core::option::Option as Kind;\n\
         #[cfg(feature = \"two\")] use core::option::Option as Kind;\n\
         #[cfg(any(feature = \"one\", feature = \"two\"))] pub fn kind(_: Kind<u8>) {}\n\
         #[cfg(not(feature = \"one\"))] pub fn run(_: Vec<u8>) {}\n\
         #[cfg(unix)] mod part { pub fn go() {} }\n\
         #[cfg(windows)] mod part { pub fn go() {} }\n\
         pub fn far() { part::go(); }\n";
    let found = banned(&library(source), &["std::vec::Vec"]);
    assert_eq!(found, ["4 std::vec::Vec"]);
}

const WITHOUT_THE_LIBRARY: [(&str, &str); 4] = [
    (
        "#![no_std]\n#[macro_export] macro_rules! made { () => { std::process::id() } }\n",
        "2 std::process::id",
    ),
    (
        "#![no_std]\n#[macro_export] macro_rules! made { () => { ::std::process::id() } }\n",
        "2 std::process::id",
    ),
    (
        "#![no_std]\npub fn run() { fore::json!(::std::process::id()); }\n",
        "2 std::process::id",
    ),
    (
        "#![cfg_attr(not(feature = \"std\"), no_std)]\nuse core::num::*;\n\
         #[cfg(feature = \"std\")] pub fn run() -> u32 { std::process::id() }\n\
         #[cfg(all(test, not(feature = \"std\")))] pub fn far() {}\n\
         #[cfg(test)] mod tests { use super::*; use std::string::String; }\n",
        "3 std::process::id",
    ),
];

#[test]
fn the_word_std_names_the_standard_library_in_a_build_without_it() {
    for (source, expected) in WITHOUT_THE_LIBRARY {
        assert_eq!(banned(&library(source), &[ID]), [expected], "{source}");
    }
}

#[test]
fn a_macro_with_two_conditional_definitions_is_read_alike_in_every_file() {
    let names = Vec::from_iter((0..30).map(|number| format!("part{number}")));
    let lines = names.iter().map(|name| format!("pub mod {name};\n"));
    let library = format!("#[macro_use] mod macros;\n{}", String::from_iter(lines));
    let macros = "#[cfg(feature = \"new\")] macro_rules! same { ($($one:tt)*) => { $($one)* } }\n\
                  #[cfg(not(feature = \"new\"))] macro_rules! same { ($($one:tt)*) => { $($one)* } }\n";
    let calling = "same! { #[cfg_attr(feature = \"more\", inline)] pub fn go() {} }\n";
    let paths = Vec::from_iter(names.iter().map(|name| format!("src/{name}/mod.rs")));
    let calling = paths.iter().map(|path| (path.as_str(), calling));
    let own = [
        ("src/lib.rs", library.as_str()),
        ("src/macros/mod.rs", macros),
    ];
    compiled(&Vec::from_iter(own.into_iter().chain(calling))).passes();
}

#[test]
fn a_condition_the_compiler_cannot_read_is_incomplete() {
    for condition in ["feature=extra", "not(unix, windows)", "target_os=linux"] {
        let source = format!("#[cfg({condition})] pub fn run() {{}}\n");
        let consumer = written(&[("src/lib.rs", &source)]);
        consumer.fails("dependency analysis incomplete: Rust condition is not analyzed: cfg(");
    }
}

#[test]
fn a_name_that_no_condition_gives_is_read_in_the_build_without_any() {
    let source = "pub mod own { pub fn id() -> u32 { 1 } }\nuse std::process::*;\n\
                  #[cfg(feature = \"one\")] use own::id;\n\
                  #[cfg(all(feature = \"two\", not(feature = \"one\")))] use own::id;\n\
                  #[cfg(all(feature = \"one\", not(feature = \"two\")))] pub fn far() {}\n\
                  pub fn run() -> u32 { id() }\n";
    assert_eq!(banned(&library(source), &[ID]), ["6 std::process::id"]);
}

const SYSTEMS: [&str; 13] = [
    "aix",
    "android",
    "dragonfly",
    "emscripten",
    "freebsd",
    "fuchsia",
    "haiku",
    "hurd",
    "illumos",
    "ios",
    "macos",
    "netbsd",
    "openbsd",
];
const PROCESSORS: [&str; 13] = [
    "aarch64",
    "arm",
    "avr",
    "bpf",
    "csky",
    "hexagon",
    "loongarch64",
    "mips",
    "powerpc",
    "riscv32",
    "riscv64",
    "s390x",
    "sparc",
];

#[test]
fn the_condition_that_asks_the_most_is_given_its_build_first() {
    let alone =
        |key: &str, value: &str| format!("#[cfg(all({key} = \"{value}\"))] pub mod {value} {{}}\n");
    let systems = SYSTEMS.map(|system| alone("target_os", system));
    let processors = PROCESSORS.map(|processor| alone("target_arch", processor));
    let pairs = SYSTEMS.iter().zip(PROCESSORS.iter().rev());
    let pairs = pairs.map(|(system, processor)| {
        format!(
            "#[cfg(all(target_os = \"{system}\", target_arch = \"{processor}\"))] pub mod with_{system} {{}}\n"
        )
    });
    let source = String::from_iter(systems.into_iter().chain(processors).chain(pairs));
    library(&source).passes();
}

#[test]
fn an_attribute_that_tells_of_no_name_asks_for_no_build() {
    let pairs = SYSTEMS.into_iter().zip(PROCESSORS);
    let turned = SYSTEMS.into_iter().zip(PROCESSORS.into_iter().rev());
    for attribute in ["inline", "must_use", "allow(dead_code)", "doc = \"One\""] {
        let pairs = pairs.clone().chain(turned.clone()).enumerate();
        let items = pairs.map(|(number, (system, processor))| {
            format!(
                "#[cfg_attr(all(target_os = \"{system}\", target_arch = \"{processor}\"), {attribute})]\n\
                 pub fn go{number}() -> u8 {{ 1 }}\n"
            )
        });
        library(&String::from_iter(items)).passes();
    }
}

#[test]
fn an_attribute_under_a_condition_asks_for_no_build_of_the_item_below_it() {
    let pairs = SYSTEMS.into_iter().zip(PROCESSORS);
    let pairs = pairs.chain([("wasi", "wasm32")]);
    let items = pairs.map(|(system, processor)| {
        format!(
            "#[cfg_attr(target_os = \"{system}\", inline)]\n\
             #[cfg(target_arch = \"{processor}\")] pub fn {system}() {{}}\n"
        )
    });
    library(&String::from_iter(items)).passes();
}

#[test]
fn a_test_beside_the_code_is_read_as_the_test_build_has_it() {
    for inside in [
        "struct Level; impl Level { fn one() -> i32 { 1 } } Level::one();",
        "#[derive(Clone)] enum Level { One } let _ = Level::One;",
        "use crate::b as other; other::value();",
    ] {
        rust(&format!("#[test] fn run() {{ {inside} }}")).passes();
    }
    rust("#[test] fn run() { crate::b::absent::value(); }")
        .rejects("unresolved Rust name crate::b::absent::value");
}
