use super::namesakes::{outgoing_of, used_outside};
use crate::structural_lint::tests::architecture::dependency_rules::measured;
use crate::structural_lint::tests::architecture::{
    Consumer, INCOMPLETE, Language, declared, messages, rust,
};
use serde_json::json;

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

const KEYS: [&str; 10] = [
    "pub struct Value { #[serde(skip)] x: i32, #[serde(flatten)] y: u8 }",
    "pub enum Value { One, #[serde(other)] Other }",
    "pub struct Value<'a> { #[serde(borrow)] x: &'a str }",
    "#[serde(crate = \"serde\", transparent)] pub struct Value { x: i32 }",
    "#[serde(deny_unknown_fields, rename_all = \"camelCase\")] pub struct Value { x: i32 }",
    "#[serde(tag = \"kind\", content = \"body\")] pub enum Value { One { x: i32 } }",
    "#[serde(untagged, rename_all_fields = \"camelCase\")] pub enum Value { One(i32) }",
    "pub struct Value { #[serde(rename(serialize = \"a\", deserialize = \"b\"), alias = \"c\")] x: i32 }",
    "#[serde(bound(serialize = \"T: Clone\", deserialize = \"T: Copy\"))] pub struct Value<T> { x: T }",
    "#[serde(bound = \"T: std::fmt::Debug\")] pub struct Value<T> { x: T }",
];

#[test]
fn every_word_that_serde_takes_is_known() {
    for item in KEYS {
        let source = format!("#[derive(serde::Serialize, serde::Deserialize)] {item}\n");
        declared("[std, serde]", &source).passes();
    }
}

#[test]
fn a_path_in_a_serde_attribute_is_a_dependency() {
    for attribute in [
        "with = \"crate::b\"",
        "bound(serialize = \"i32: crate::b::Bound\")",
        "from = \"crate::b::Bound\"",
        "default = \"crate::b::made::<u8>\"",
        "default = \"<crate::b::Held>::made\"",
        "default = \"<u8 as crate::b::Bound>::made\"",
        "with = \"std::vec::Vec::<crate::b::Held>\"",
    ] {
        let source = format!(
            "#[derive(serde::Serialize)]\n#[serde({attribute})] pub struct Value {{ x: i32 }}\n"
        );
        let consumer = declared("[std, serde]", &source);
        consumer
            .target("pub trait Bound { fn made() {} }\npub struct Held;\npub fn made<T>() {}\n");
        let expected = json!({"src/b": ["src/a/mod.rs:2 uses src/b/mod.rs"]});
        assert_eq!(used_outside(&consumer, "src/a"), expected, "{attribute}");
    }
}

#[test]
fn a_serde_callback_of_the_type_itself_is_no_dependency() {
    let consumer = declared(
        "[std, serde]",
        "#[derive(serde::Serialize)] pub struct Value { \
         #[serde(skip_serializing_if = \"Self::empty\")] x: i32 } \
         impl Value { fn empty(_: &i32) -> bool { true } }",
    );
    consumer.passes();
}

#[test]
fn unanalyzed_attributes_are_incomplete() {
    for source in [
        "#[derive(serde::Deserialize)] #[serde(unknown = \"value\")] pub struct Value;",
        "#[derive(serde::Serialize)] pub struct Value { #[serde(rename(any = \"x\"))] x: i32 }",
        "#[derive(serde::Deserialize)] pub struct Value { #[serde(default = \"crate::b::lost::<u8>\")] x: i32 }",
        "#[derive(serde::Deserialize)] pub struct Value { #[serde(default = \"<crate::b::Lost>::made\")] x: i32 }",
        "#[derive(serde::Deserialize)] pub struct Value { #[serde(default = \"1\")] x: i32 }",
        "#[derive(custom::Debug)] pub struct Value;",
        "#[std::prelude::v1::derive(custom::Debug)] pub struct Value;",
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

#[test]
fn a_foreign_derive_knows_the_helper_attribute_beside_it() {
    for attributes in [
        "#[derive(custom::Error)] #[error(\"x\")]",
        "#[error(\"x\")] #[derive(custom::Error)]",
        "#[cfg_attr(unix, derive(custom::Error))] #[cfg_attr(unix, error(\"x\"))]",
    ] {
        let consumer = declared("[std, custom]", &format!("{attributes} pub struct Own;"));
        only_reports(
            &consumer,
            "Rust derive expansion is not analyzed: custom::Error",
        );
    }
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
        rust(unknown).fails("unresolved Rust name strange;");
    }
    rust("#[rustfmt] pub fn a() {}").fails("unresolved Rust name rustfmt;");
    let consumer = Consumer::new(Language::Rust);
    consumer.write("src/lib.rs", "#![strange]\npub mod a; pub mod b;\n");
    consumer.fails("unresolved Rust name strange;");
}

const CHECKED: [&str; 3] = [
    "use crate::MODULE;\nmacro_rules! marked { () => { \
     #[tool::checked(MODULE::tree::tree)] pub fn made() {} }; }\n",
    "pub fn made() { use crate::MODULE; \
     tool::marked!(#[tool::checked(MODULE::tree::tree)] struct Value;); }\n",
    "pub fn made() { use crate::*; \
     tool::marked!(#[tool::checked(MODULE::tree::tree)] struct Value;); }\n",
];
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

#[test]
fn an_argument_of_a_foreign_attribute_in_a_macro_names_a_module_called_like_a_tool() {
    for module in TOOLS.into_iter().chain(["reports"]) {
        for caller in CHECKED {
            let consumer = with_a_closed_tree(module, caller.replace("MODULE", module));
            consumer.external("rust: [std, tool]");
            only_reports(&consumer, "past its entry");
        }
    }
}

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
        declared("[std, tool]", &source).fails("unresolved Rust name clippy::run;");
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

const STANDARD_UNDER_A_CONDITION: [&str; 5] = [
    "#[cfg_attr(test, derive(Debug))] pub struct Value;",
    "#[cfg_attr(all(unix, docsrs), inline, must_use)] pub fn a() -> u8 { 1 }",
    "#[cfg_attr(unix, unsafe(no_mangle))] pub extern \"C\" fn a() {}",
    "#[cfg_attr(unix, cfg(test))] pub struct Value;",
    "#[cfg_attr(unix, cfg_attr(test, derive(Debug), rustfmt::skip))] pub struct Value;",
];

// INVARIANT: I069
#[test]
fn an_attribute_inside_cfg_attr_is_analyzed_as_written_without_it() {
    for kept in STANDARD_UNDER_A_CONDITION {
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
        rust(unknown).fails("unresolved Rust name strange;");
    }
    declared(
        "[std, custom]",
        "#[cfg_attr(test, derive(custom::Debug))] pub struct Value;",
    )
    .fails("custom::Debug");
    let checked = "#[cfg_attr(unix, cfg(windows))] pub fn run() { crate::missing::run() }";
    rust(checked).fails("unresolved Rust name crate::missing::run;");
    rust(&format!("#[cfg(unix)] {checked}")).passes();

    for path in ["path = \"a.rs\"", "cfg_attr(test, path = \"a.rs\")"] {
        let consumer = rust(&format!("#[cfg_attr(unix, {path})] mod system;"));
        for file in ["src/a/a.rs", "src/a/system.rs"] {
            consumer.write(file, "pub fn run() -> i32 { crate::b::value() }\n");
        }
        consumer.contract("src/a");
        consumer.passes();
        let used = ["a", "system"].map(|name| format!("src/a/{name}.rs:1 uses src/b/mod.rs"));
        assert_eq!(used_outside(&consumer, "src/a"), json!({ "src/b": used }));
    }
}

const OPENED_IN_ITS_BUILDS: &str = "pub mod low { pub mod swap { pub fn run() -> u8 { 2 } } }\n\
                                    pub mod far { pub mod swap { pub fn run() -> u8 { 3 } } }\n";
const ASKED_IN_THE_BUILDS_OF_ITS_LINE: [(&str, &str); 3] = [
    (
        "#[cfg(not(unix))] pub use crate::parser::swap;\npub use self::low::*;\n",
        "#[cfg(unix)] use crate::own::*;\n#[cfg(not(unix))] use crate::own::far::*;\npub fn run() -> u8 {\nswap::run() }\n",
    ),
    (
        "#[cfg(not(unix))] pub use crate::parser::swap;\npub use self::low::*;\n",
        "use crate::parser::*;\npub fn run() -> u8 { #[cfg(unix)] use crate::own::*;\n#[cfg(not(unix))] use crate::own::far::*;\nswap::run() }\n",
    ),
    (
        "#[cfg(not(unix))] pub use std::mem::*;\n#[cfg(unix)] pub use self::low::*;\n",
        "use crate::parser::*;\npub fn run() -> u8 { #[cfg(unix)] use crate::own::*;\n#[cfg(not(unix))] use crate::own::far::*;\nswap::run() }\n",
    ),
];

#[test]
fn a_facade_is_asked_in_the_builds_of_the_line_that_opens_it() {
    let library = "pub mod app;\npub mod own;\npub mod parser;\n";
    let parser = "pub mod swap { pub fn run() -> u8 { 1 } }\n";
    for (facade, app) in ASKED_IN_THE_BUILDS_OF_ITS_LINE {
        let own = format!("{facade}{OPENED_IN_ITS_BUILDS}");
        let directories = [("src/own/mod.rs", &*own), ("src/parser/mod.rs", parser)];
        let found = outgoing_of(library, app, &directories);
        let called = json!("src/app/mod.rs:4 uses src/own/mod.rs");
        assert_eq!(
            found["src/own"].as_array().unwrap().last(),
            Some(&called),
            "{app}"
        );
        let found = found["src/parser"].to_string();
        assert!(!found.contains("mod.rs:4"), "{app}{found}");
    }
}

#[test]
fn an_attribute_is_named_in_the_scope_around_its_item() {
    for item in [
        "extern \"C\" { fn now(); }",
        "mod inner {}",
        "use crate::b::value as other;",
        "struct Value;",
        "fn other() {}",
    ] {
        for source in [
            format!("use custom::*; #[made] {item}"),
            format!("pub fn run() {{ use custom::*; #[made] {item} }}"),
        ] {
            declared("[std, custom]", &source).passes();
        }
    }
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
