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

const STANDARD_ITEMS: [&str; 34] = [
    "mod doc {}",
    "#[test] #[ignore] #[should_panic(expected = \"x\")] fn tested() { panic!(\"x\") }",
    "#[derive(Debug)] pub struct Value;",
    "#[automatically_derived] impl Clone for Value { fn clone(&self) -> Self { Self } }",
    "#[macro_export] #[collapse_debuginfo(yes)] macro_rules! token { () => {}; }",
    "#[macro_use] #[no_implicit_prelude] pub mod nested {}",
    "#[allow(dead_code)] #[warn(unused)] #[deny(unused_must_use)] #[forbid(unsafe_code)] fn a() {}",
    "#[expect(dead_code)] fn b() {}",
    "#[allow(clippy::all, rustdoc::all)] fn m() {}",
    "#[derive(Default)] pub enum Chosen { #[default] First }",
    "#[deprecated] #[must_use] #[inline] pub fn c() -> u8 { 1 }",
    "#[cold] #[track_caller] #[doc /* note */ = \"text\"] pub fn d() {}",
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
    "#[rustfmt /* note */ ::other] #[rustfmt::skip::macros(vec)] #[clippy::other] #[diagnostic::other] pub fn i() {}",
    "pub enum Placed { #[non_exhaustive] Full { #[doc = \"size\"] size: u8 } }",
    "pub fn j(#[allow(unused)] n: u8) { #[rustfmt::skip] let _ = 1; #[allow(unused)] {} }",
    "pub trait Named { #[must_use] fn name(&self) -> u8; }",
    "impl Layout { #[inline] pub fn width<#[allow(unused)] T>(&self) -> u8 { \
     match self.size { #[allow(unused)] 0 => 1, _ => 2 } } }",
    "#[cfg(windows)] #[proc_macro] pub fn l() {}",
    "macro_rules! body { () => { #[rustfmt::skip] #[cfg_attr(unix, allow(rustdoc::all))] \
     #[instruction_set(arm::a32)] pub fn made() { #![allow(clippy::all)] } }; }",
    "macro_rules! levels { () => { # /* note */ [warn(clippy::all)] #[deny(clippy::all)] #[forbid(clippy::all)] \
     #[expect(clippy::all)] #[clippy::other] #[diagnostic::other] pub fn made() {} }; }",
    "macro_rules! repeated { ($($text:literal),*) => { #[$(allow(clippy::all, reason = $text))*] \
     #[cfg_attr(unix, $(rustfmt::skip, doc = $text),*)] \
     #[cfg_attr(unix $(, deny(clippy::all, reason = $text))*)] \
     #[cfg_attr(unix, $(doc = $text,)* rustfmt::skip)] \
     #[cfg_attr(unix, $(doc = $text,)* warn(clippy::all))] pub fn made() {} }; }",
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

    for unknown in [
        "#[strange] pub fn a() {}",
        "#[unsafe(strange)] pub fn a() {}",
        "pub struct Value { #[strange] x: u8 }",
    ] {
        rust(unknown).fails("unresolved Rust name a::strange;");
    }
    rust("#[rustfmt] pub fn a() {}").fails("unresolved Rust name a::rustfmt;");
    let consumer = Consumer::new(Language::Rust);
    consumer.write("src/lib.rs", "#![strange]\npub mod a; pub mod b;\n");
    consumer.fails("unresolved Rust name strange;");
}

const CHECKED: [&str; 2] = [
    "use crate::MODULE;\nmacro_rules! marked { () => { \
     #[tool::checked(MODULE::tree::tree)] pub fn made() {} }; }\n",
    "pub fn made() { use crate::MODULE; \
     tool::marked!(#[tool::checked(MODULE::tree::tree)] struct Value;); }\n",
];
const UNSEEN: &str = "pub fn made() { use crate::*; \
     tool::marked!(#[tool::checked(MODULE::tree::tree)] struct Value;); }\n";
const TOOLS: [&str; 5] = ["arm", "clippy", "diagnostic", "rustdoc", "rustfmt"];

fn with_a_closed_tree(module: &str, caller: String) -> Consumer {
    let root = format!("pub mod cli; pub mod {module};\n");
    let files = [
        ("src/lib.rs".to_owned(), root.as_str()),
        ("src/cli/mod.rs".to_owned(), caller.as_str()),
        (format!("src/{module}/mod.rs"), "pub mod tree;\n"),
        (format!("src/{module}/tree.rs"), "pub fn tree() {}\n"),
    ];
    measured(Language::Rust, "entry-bypass", &files)
}

// DECISION: D136
#[test]
fn an_argument_of_a_foreign_attribute_in_a_macro_names_a_module_called_like_a_tool() {
    for module in TOOLS.into_iter().chain(["reports"]) {
        for caller in CHECKED {
            let consumer = with_a_closed_tree(module, caller.replace("MODULE", module));
            consumer.external("rust: [std, tool]");
            only_reports(&consumer, "past its entry");
        }
        let unseen = with_a_closed_tree(module, UNSEEN.replace("MODULE", module));
        unseen.external("rust: [std, tool]");
        unseen.fails(&format!("unresolved Rust name cli::{module};"));
    }
}

// DECISION: D136
#[test]
fn a_standard_name_in_a_macro_is_no_module_of_the_project_called_the_same() {
    for (module, attribute) in [
        ("arm", "instruction_set(arm::tree)"),
        ("clippy", "allow(clippy::tree)"),
        (
            "clippy",
            "cfg_attr(unix, inline, deny(dead_code, clippy::tree))",
        ),
        ("clippy", "clippy::tree"),
        ("diagnostic", "diagnostic::tree"),
        ("rustdoc", "expect(rustdoc::tree)"),
        ("rustfmt", "cfg_attr(unix, rustfmt::tree)"),
    ] {
        let body =
            format!("macro_rules! body {{ () => {{ #[{attribute}] pub fn made() {{}} }}; }}");
        let caller = format!("use crate::{module};\n{body}\n");
        with_a_closed_tree(module, caller).passes();
    }
}

// DECISION: D136
#[test]
fn a_standard_name_in_tokens_given_to_a_macro_is_no_name_of_the_project() {
    for attribute in [
        "#[allow(clippy::all)] #[rustfmt::skip]",
        "#[r#allow(r#clippy::all)] #[r#cfg_attr(unix, r#rustfmt::skip)]",
        "#(#[warn(rustdoc::all)])*",
        "#[cfg_attr(unix #(, allow(clippy::all, reason = #text))*)]",
        "#[cfg_attr(unix, #(#extra,)* allow(clippy::all))]",
    ] {
        let source = format!("pub fn made() {{ custom::quote!({attribute} struct Value;); }}");
        declared("[std, custom]", &source).passes();
    }
}

// DECISION: D136
#[test]
fn a_name_like_a_tool_elsewhere_in_a_macro_is_a_name_of_the_project() {
    for tokens in [
        "clippy::run()",
        "vec![clippy::run()]",
        "#(clippy::run();)*",
        "#{value, clippy::run()}",
        "allow(clippy::run)",
        "#[tool::allow(clippy::run)] struct Value;",
        "#[#(#path::)* allow(clippy::run)] struct Value;",
        "#[tool::checked(allow(clippy::run))] struct Value;",
        "#[tool::checked(with = clippy::run)] struct Value;",
        "#[inline(clippy::run)] struct Value;",
        "#[instruction_set(clippy::run)] struct Value;",
        "#[doc = clippy::run] struct Value;",
    ] {
        let source = format!("pub fn made() {{ tool::marked!({tokens}); }}");
        declared("[std, tool]", &source).fails("unresolved Rust name a::clippy;");
    }
}

const MARKED: [(&str, &str); 6] = [
    ("", "test(crate::b::value)"),
    ("", "diagnostic::checked(crate::b::value)"),
    (
        "$($text:literal)*",
        "cfg_attr(unix $(, NOTE, doc = $text)*)",
    ),
    (
        "$($text:literal)*",
        "cfg_attr(unix, allow(dead_code) $(, NOTE, doc = $text)*)",
    ),
    (
        "$($why:literal)?; $($text:literal)?",
        "$(allow(dead_code, reason = $why))? $(cfg_attr(unix, NOTE, doc = $text))?",
    ),
    ("", "doc = include_str!(\"../b/value.txt\")"),
];
const CALLED: [&str; 3] = [
    "macro_rules! page { (#[$check:path]) => { pub fn made() -> i32 { $check() } }; } \
     page!(#[crate::b::value]);",
    "macro_rules! page { (#[expect($check:path)]) => { pub fn made() -> i32 { $check() } }; } \
     page!(#[expect(crate::b::value)]);",
    "pub fn made() { custom::quote!( \
     #[cfg_attr(unix #(, custom::checked(crate::b::value, #text))*)] struct Value; ); }",
];

// DECISION: D136
#[test]
fn no_place_in_an_attribute_of_a_macro_hides_a_dependency() {
    let bodies = MARKED.map(|(matched, attribute)| {
        let attribute = attribute.replace("NOTE", "doc = include_str!(\"../b/value.txt\")");
        format!("macro_rules! marked {{ ({matched}) => {{ #[{attribute}] pub fn made() {{}} }}; }}")
    });
    for source in bodies.into_iter().chain(CALLED.map(str::to_owned)) {
        let source = format!("use custom::{{diagnostic, test}}; {source}");
        let consumer = declared("[std, custom]", &source);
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
