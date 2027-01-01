use super::project::{compiled, written};
use crate::structural_lint::tests::architecture::disallowed::banned;

const CUT_OFF: [&str; 7] = [
    "use std::fs",
    "pub const ONE: u8 = 1",
    "pub static ONE: u8 = 1",
    "pub type One = u8",
    "pub struct One(u8)",
    "extern crate std",
    "pub mod part { pub fn run() {} }\nuse part::run",
];

#[test]
fn a_file_cut_off_before_its_last_sign_is_malformed() {
    for source in CUT_OFF {
        let consumer = written(&[("src/lib.rs", source)]);
        consumer.fails("dependency analysis incomplete: malformed source syntax");
    }
}

#[test]
fn a_file_is_included_from_a_directory_above_the_current_one() {
    let app = "include!(\"./../part/shared.rs\");\npub fn run() -> u8 { one() }\n";
    let shared = "pub fn one() -> u8 { 1 }\n";
    let files = [
        ("src/lib.rs", "pub mod app;\n"),
        ("src/app/mod.rs", app),
        ("src/part/shared.rs", shared),
    ];
    compiled(&files).passes();
}

#[test]
fn a_file_included_in_the_text_of_a_foreign_macro_is_told_as_unread() {
    let library = "fore::none! { include!(\"part.rs\"); }\n";
    let consumer = compiled(&[("src/lib.rs", library), ("src/part.rs", "")]);
    consumer.fails("Rust source include in the text of an unread macro is not analyzed");
}

#[test]
fn a_file_that_includes_itself_is_told_so() {
    let consumer = written(&[("src/lib.rs", "include!(\"lib.rs\");\n")]);
    consumer.fails("dependency analysis incomplete: Rust source includes itself: src/lib.rs");
}

#[test]
fn the_file_of_a_module_in_a_function_body_is_told_as_unread() {
    let app = "pub fn run() -> u8 { #[path = \"../part/lazy.rs\"] mod lazy; lazy::one() }\n";
    let files = [
        ("src/lib.rs", "pub mod app;\n"),
        ("src/app/mod.rs", app),
        ("src/part/lazy.rs", "pub fn one() -> u8 { 1 }\n"),
    ];
    let message = "file of a Rust module declared in a function body is not analyzed";
    compiled(&files).fails(message);
}

#[test]
fn a_file_that_one_build_reads_as_two_modules_is_told() {
    let twice = "#[path = \"../part/both.rs\"] pub mod both;\npub fn help() {}\n";
    let both = ("src/part/both.rs", "pub fn run() { super::help() }\n");
    let files = [
        ("src/lib.rs", "pub mod one;\npub mod two;\n"),
        ("src/one/mod.rs", twice),
        ("src/two/mod.rs", twice),
        both,
    ];
    let message = "Rust source is declared by multiple modules: src/part/both.rs";
    compiled(&files).fails(message);
}

#[test]
fn a_file_of_two_modules_gives_one_answer_in_every_run() {
    let twice = "#[path = \"../part/both.rs\"] pub mod both;\npub use std::";
    let more = (0..10).map(|index| {
        format!("#[cfg(feature = \"f{index}\")] pub fn f{index}() {{}}\npub mod m{index} {{}}\n")
    });
    let root = String::from("pub mod one;\npub mod two;\n") + &more.collect::<String>();
    let both = "pub fn run(a: &mut u8, b: &mut u8) { super::place::swap(a, b) }\n";
    let files = [
        ("src/lib.rs", root.as_str()),
        ("src/one/mod.rs", &format!("{twice}mem as place;\n")),
        ("src/two/mod.rs", &format!("{twice}ptr as place;\n")),
        ("src/part/both.rs", both),
    ];
    let consumer = written(&files);
    banned(&consumer, &["std::mem::swap", "std::ptr::swap"]);
    let first = consumer.located();
    for _ in 0..24 {
        assert_eq!(consumer.located(), first);
    }
}

#[test]
fn a_file_that_each_build_reads_as_one_module_is_whole() {
    let part = "#[cfg(unix)] #[path = \"part/both.rs\"] pub mod one;\n\
         #[cfg(windows)] #[path = \"part/both.rs\"] pub mod two;\n";
    let both = ("src/part/both.rs", "pub fn run() {}\n");
    compiled(&[("src/lib.rs", part), both]).passes();
}
