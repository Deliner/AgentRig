use crate::structural_lint::tests::architecture::dependency_rules::measured;
use crate::structural_lint::tests::architecture::{
    Consumer, INCOMPLETE, Language, declared, messages, rust,
};

// DECISION: D136
#[test]
fn attributes_keep_the_dependencies_they_name_or_guard() {
    let checks = "mod checks { pub fn run() -> i32 { crate::b::value() } }";
    let cases = [
        (
            "[std, serde]",
            "#[derive(serde::Deserialize)] pub struct Value { \
             #[serde(default = \"crate::b::value\")] x: i32 }"
                .to_owned(),
        ),
        ("[std]", format!("#[cfg(test)] {checks}")),
        (
            "[std]",
            format!("#[cfg(not(target_os = \"none\"))] {checks}"),
        ),
        ("[std]", format!("#[cfg(feature = \"extra\")] {checks}")),
        (
            "[std]",
            "#[unsafe(no_mangle)] pub extern \"C\" fn run() -> i32 { crate::b::value() } \
             #[export_name = \"other\"] pub fn other() {}"
                .to_owned(),
        ),
        (
            "[std, wasm_bindgen]",
            "use wasm_bindgen::prelude::*; \
             #[wasm_bindgen] pub fn run() -> i32 { crate::b::value() }"
                .to_owned(),
        ),
        (
            "[std]",
            "#![expect(unused)] #[expect(dead_code)] pub fn run() -> i32 { crate::b::value() }"
                .to_owned(),
        ),
    ];
    for (external, source) in cases {
        let consumer = declared(external, &source);
        consumer.passes();
        consumer.cycles();
    }
}

#[test]
fn attribute_string_labels_are_not_dependencies() {
    let consumer = declared(
        "[std, serde]",
        "#[derive(serde::Deserialize)] pub struct Value { \
         #[serde(rename = \"crate::missing::value\")] x: i32 }",
    );
    consumer.passes();
    consumer.back_edge();
    consumer.passes();
}

#[test]
fn unanalyzed_attributes_are_incomplete() {
    for source in [
        "#[derive(serde::Deserialize)] #[serde(unknown = \"value\")] pub struct Value;",
        "#[derive(custom::Debug)] pub struct Value;",
        "use custom::Debug; #[derive(Debug)] pub struct Value;",
        "#[crate::b::attribute] pub fn run() {}",
    ] {
        declared("[std, serde, custom]", source).fails(INCOMPLETE);
    }
}

#[test]
fn standard_derives_compile_without_dependencies() {
    let consumer = rust(
        "#[derive(Debug, Clone, Default)] pub struct Value; \
         pub fn run() -> i32 { let _ = format!(\"{:?}\", Value); 7 }",
    );
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
}

const STANDARD_ITEMS: [&str; 31] = [
    "#[test] #[ignore] #[should_panic(expected = \"x\")] fn tested() { panic!(\"x\") }",
    "#[derive(Debug)] pub struct Value;",
    "#[automatically_derived] impl Clone for Value { fn clone(&self) -> Self { Self } }",
    "#[macro_export] #[collapse_debuginfo(yes)] macro_rules! token { () => {}; }",
    "#[macro_use] #[no_implicit_prelude] pub mod nested {}",
    "#[allow(dead_code)] #[warn(unused)] #[deny(unused_must_use)] #[forbid(unsafe_code)] fn a() {}",
    "#[expect(dead_code)] fn b() {}",
    "#[deprecated] #[must_use] #[inline] pub fn c() -> u8 { 1 }",
    "#[cold] #[track_caller] #[doc = \"text\"] pub fn d() {}",
    "#[diagnostic::on_unimplemented(message = \"m\")] pub trait Shown {}",
    "#[diagnostic::do_not_recommend] impl Shown for u8 {}",
    "#[link(name = \"c\")] unsafe extern \"C\" { #[link_name = \"getpid\"] pub fn process() -> i32; }",
    "#[no_link] extern crate core as linked;",
    "#[repr(C)] #[non_exhaustive] pub struct Layout { pub size: u8 }",
    "#[unsafe(no_mangle)] pub extern \"C\" fn e() {}",
    "#[unsafe(export_name = \"renamed\")] #[unsafe(link_section = \"__TEXT,__f\")] pub fn f() {}",
    "#[unsafe(naked)] pub extern \"C\" fn g() { core::arch::naked_asm!(\"ret\") }",
    "#[used] static KEPT: u8 = 1;",
    "#[global_allocator] static HEAP: std::alloc::System = std::alloc::System;",
    "#[rustfmt::skip] #[clippy::cognitive_complexity = \"9\"] pub fn h() {}",
    "#[rustfmt::other] #[clippy::other] #[diagnostic::other] pub fn i() {}",
    "pub enum Placed { #[non_exhaustive] Full { #[doc = \"size\"] size: u8 } }",
    "pub fn j(#[allow(unused)] n: u8) { #[rustfmt::skip] let _ = 1; #[allow(unused)] {} }",
    "pub trait Named { #[must_use] fn name(&self) -> u8; }",
    "impl Layout { #[inline] pub fn width<#[allow(unused)] T>(&self) -> u8 { \
     match self.size { #[allow(unused)] 0 => 1, _ => 2 } } }",
    "#[cfg(windows)] #[proc_macro] pub fn l() {}",
    "macro_rules! body { () => { #[rustfmt::skip] #[cfg_attr(unix, allow(rustdoc::all))] \
     #[instruction_set(arm::a32)] pub fn made() { #![allow(clippy::all)] } }; }",
    "macro_rules! levels { () => { #[warn(clippy::all)] #[deny(clippy::all)] #[forbid(clippy::all)] \
     #[expect(clippy::all)] #[clippy::other] #[diagnostic::other] pub fn made() {} }; }",
    "macro_rules! repeated { ($($text:literal),*) => { #[$(allow(clippy::all, reason = $text))*] \
     #[cfg_attr(unix, $(rustfmt::skip, doc = $text),*)] \
     #[cfg_attr(unix $(, deny(clippy::all, reason = $text))*)] pub fn made() {} }; }",
    "#[cfg(windows)] #[link(name = \"k\", kind = \"raw-dylib\")] \
     extern \"C\" { #[link_ordinal(1)] pub fn numbered(); }",
    "#[cfg(target_os = \"none\")] #[instruction_set(arm::a32)] \
     #[target_feature(enable = \"neon\")] fn k() {}",
];
const STANDARD_CRATE: &str = "#![crate_name = \"sample\"]
#![crate_type = \"lib\"]
#![no_main]
#![no_builtins]
#![recursion_limit = \"256\"]
#![type_length_limit = \"1000000\"]
#![windows_subsystem = \"windows\"]
#![debugger_visualizer(gdb_script_file = \"view.py\")]
#![cfg_attr(windows, feature(sample))]
#[path = \"placed.rs\"] pub mod moved;
pub mod a; pub mod b;
";
const PROCEDURAL: &str = "extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro] pub fn made(items: TokenStream) -> TokenStream { items }
#[proc_macro_derive(Value)] pub fn derived(items: TokenStream) -> TokenStream { items }
#[proc_macro_attribute] pub fn marked(_: TokenStream, items: TokenStream) -> TokenStream { items }
mod a; mod b;
";
const WITHOUT_STD: &str = "#![no_std]
#[panic_handler] fn stop(_: &core::panic::PanicInfo) -> ! { loop {} }
pub mod a; pub mod b;
";
const BYPASS: [(&str, &str); 4] = [
    (
        "src/lib.rs",
        "pub mod cli;\npub mod lint;\n#[macro_export]\nmacro_rules! token { () => {}; }\n",
    ),
    (
        "src/cli/mod.rs",
        "pub fn run() -> i32 { crate::lint::tree::tree() }\n",
    ),
    ("src/lint/mod.rs", "pub mod tree;\n"),
    ("src/lint/tree.rs", "pub fn tree() -> i32 { 2 }\n"),
];

fn only_reports(consumer: &Consumer, expected: &str) {
    let found = consumer.lint();
    let [only] = messages(&found)[..] else {
        panic!("{:?}", messages(&found));
    };
    assert!(only.contains(expected), "{only}");
}

// INVARIANT: I057
#[test]
fn a_standard_attribute_is_not_a_name_of_the_project() {
    let consumer = rust(&STANDARD_ITEMS.join("\n"));
    consumer.write("src/lib.rs", STANDARD_CRATE);
    consumer.write("src/view.py", "");
    consumer.write("src/placed.rs", "");
    consumer.contract("src");
    consumer.compiles("src/lib.rs", &[]);
    consumer.compiles("src/lib.rs", &["--test"]);
    consumer.passes();

    let consumer = Consumer::new(Language::Rust);
    consumer.write("src/lib.rs", WITHOUT_STD);
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();

    let consumer = declared("[std, proc_macro]", "");
    consumer.write("src/lib.rs", PROCEDURAL);
    consumer.compiles_macros("src/lib.rs");
    consumer.passes();

    let consumer = measured(Language::Rust, "entry-bypass", &BYPASS);
    only_reports(&consumer, "past its entry");

    rust("#[strange] pub fn a() {}").fails("unresolved Rust name a::strange;");
    rust("#[rustfmt] pub fn a() {}").fails("unresolved Rust name a::rustfmt;");
    let consumer = Consumer::new(Language::Rust);
    consumer.write("src/lib.rs", "#![strange]\npub mod a; pub mod b;\n");
    consumer.fails("unresolved Rust name strange;");
}

// DECISION: D136
#[test]
fn an_argument_of_a_foreign_attribute_in_a_macro_names_a_module_called_like_a_tool() {
    for module in ["reports", "clippy", "diagnostic", "rustfmt"] {
        let root = format!("pub mod cli; pub mod {module};\n");
        let caller = format!(
            "use crate::{module};\nmacro_rules! marked {{ () => {{ \
             #[tool::checked({module}::tree::tree)] pub fn made() {{}} }}; }}\n"
        );
        let files = [
            ("src/lib.rs".to_owned(), root.as_str()),
            ("src/cli/mod.rs".to_owned(), caller.as_str()),
            (format!("src/{module}/mod.rs"), "pub mod tree;\n"),
            (format!("src/{module}/tree.rs"), "pub fn tree() {}\n"),
        ];
        let consumer = measured(Language::Rust, "entry-bypass", &files);
        consumer.external("rust: [std, tool]");
        only_reports(&consumer, "past its entry");
    }
}

// DECISION: D136
#[test]
fn a_standard_name_in_a_macro_hides_no_dependency_in_its_brackets_or_value() {
    for (imported, attribute) in [
        ("test", "test(crate::b::value)"),
        ("diagnostic", "diagnostic::checked(crate::b::value)"),
        ("test", "doc = include_str!(\"../b/value.txt\")"),
    ] {
        let source = format!(
            "use custom::{imported}; \
             macro_rules! marked {{ () => {{ #[{attribute}] pub fn made() {{}} }}; }}"
        );
        let consumer = declared("[std, custom]", &source);
        consumer.write("src/b/value.txt", "");
        consumer.contract("src/b");
        consumer.passes();
        consumer.cycles();
    }
}

// DECISION: D136
#[test]
fn a_repetition_in_an_attribute_of_a_macro_keeps_the_dependencies_it_repeats() {
    let once = "$($text:literal)*";
    let text = "doc = include_str!(\"../b/value.txt\"), doc = $text";
    for (matched, attribute) in [
        (once, format!("cfg_attr(unix $(, {text})*)")),
        (
            once,
            format!("cfg_attr(unix, allow(dead_code) $(, {text})*)"),
        ),
        (once, format!("cfg_attr($(unix, {text})*)")),
        (
            "$($($text:literal)*);*",
            format!("cfg_attr(unix $($(, {text})*)*)"),
        ),
    ] {
        let source = format!(
            "macro_rules! marked {{ ({matched}) => {{ #[{attribute}] pub fn made() {{}} }}; }}"
        );
        let consumer = rust(&source);
        consumer.write("src/b/value.txt", "");
        consumer.contract("src/b");
        consumer.passes();
        consumer.cycles();
    }
}

// INVARIANT: I058
#[test]
fn an_attribute_inside_cfg_attr_is_analyzed_as_written_without_it() {
    for kept in [
        "#[cfg_attr(test, derive(Debug))] pub struct Value;",
        "#[cfg_attr(all(unix, docsrs), inline, must_use)] pub fn a() -> u8 { 1 }",
        "#[cfg_attr(unix, unsafe(no_mangle))] pub extern \"C\" fn a() {}",
        "#[cfg_attr(unix, cfg(test))] pub struct Value;",
        "#[cfg_attr(unix, cfg_attr(test, derive(Debug), rustfmt::skip))] pub struct Value;",
    ] {
        let consumer = rust(kept);
        consumer.compiles("src/lib.rs", &[]);
        consumer.passes();
    }
    let consumer = declared(
        "[std, serde]",
        "#[cfg_attr(test, derive(serde::Deserialize))] pub struct Value { \
         #[cfg_attr(test, cfg_attr(unix, serde(default = \"crate::b::value\")))] x: i32 }",
    );
    consumer.passes();
    consumer.cycles();

    for unknown in [
        "#[cfg_attr(test, strange)] pub struct Value;",
        "#[cfg_attr(unix, cfg_attr(test, inline, strange))] pub struct Value;",
    ] {
        rust(unknown).fails("unresolved Rust name a::strange;");
    }
    declared(
        "[std, custom]",
        "#[cfg_attr(test, derive(custom::Debug))] pub struct Value;",
    )
    .fails("custom::Debug");
    rust("#[cfg_attr(unix, cfg(docsrs))] pub struct Value;")
        .fails("Rust conditional expansion is not analyzed");

    for path in ["path = \"a.rs\"", "cfg_attr(test, path = \"a.rs\")"] {
        let consumer = rust(&format!("#[cfg_attr(unix, {path})] mod system;"));
        consumer.write("src/a/a.rs", "");
        consumer.write("src/a/system.rs", "");
        consumer.contract("src/a");
        consumer.fails("the path of a Rust module file is set under a condition");
    }
}
