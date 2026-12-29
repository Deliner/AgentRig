use super::project::{compiled, library, written};
use crate::structural_lint::tests::architecture::rust;
use crate::structural_lint::tests::architecture::rust_resolution::used_outside;
use serde_json::{Value, json};

const GIVEN_TO_A_BODY: [(&str, &str, Option<&str>); 6] = [
    (
        "Helper::new()",
        "use crate::parts::Helper;\npub fn run() {\n crate::go!()\n}",
        Some("src/app/mod.rs:4 uses src/parts/mod.rs"),
    ),
    (
        "Helper::new()",
        "use crate::parts::*;\npub fn run() {\n let _ = vec![\n crate::go!()];\n}",
        Some("src/app/mod.rs:5 uses src/parts/mod.rs"),
    ),
    (
        "Helper::new()",
        "pub fn run() {\n use crate::parts::Helper;\n crate::go!()\n}",
        Some("src/app/mod.rs:4 uses src/parts/mod.rs"),
    ),
    (
        "super::parts::Helper::new()",
        "pub fn run() {\n crate::go!()\n}",
        Some("src/app/mod.rs:3 uses src/parts/mod.rs"),
    ),
    (
        "T::make()",
        "pub fn run<T:\n crate::parts::Make>() {\n crate::go!()\n}",
        Some("src/app/mod.rs:3 uses src/parts/mod.rs"),
    ),
    ("low::run()", "pub fn run() {\n crate::go!()\n}", None),
];

fn used(files: &[(&str, &str)], directory: &str) -> Value {
    let consumer = compiled(files);
    consumer.passes();
    used_outside(&consumer, directory)
}

#[test]
fn an_own_item_hides_the_name_that_a_closed_wildcard_brings() {
    let files = [
        (
            "src/lib.rs",
            "pub mod app;\npub mod shop;\npub mod types;\n",
        ),
        ("src/types/mod.rs", "pub struct Error; pub struct Other;\n"),
        (
            "src/shop/mod.rs",
            "pub mod prelude { pub use super::*; }\nuse crate::types::*;\npub struct Error;\n",
        ),
        (
            "src/app/mod.rs",
            "pub fn run(_: crate::shop::prelude::Error) {}\n",
        ),
    ];
    let expected = json!({"src/shop": ["src/app/mod.rs:1 uses src/shop/mod.rs"]});
    assert_eq!(used(&files, "src/app"), expected);
}

#[test]
fn a_module_that_opens_itself_is_followed_as_far_as_the_path_goes() {
    for (part, app) in [
        (
            "pub use super::part; pub const WHO: usize = 1;\n",
            "pub fn run() -> usize { crate::near::part::part::part::WHO }\n",
        ),
        (
            "pub use super::*; pub mod far { pub const WHO: usize = 1; }\n",
            "pub fn run() -> usize { crate::near::part::part::far::WHO }\n",
        ),
    ] {
        let files = [
            ("src/lib.rs", "pub mod app;\npub mod near;\n"),
            ("src/near/mod.rs", "pub mod part;\n"),
            ("src/near/part.rs", part),
            ("src/app/mod.rs", app),
        ];
        let expected = json!({"src/near": ["src/app/mod.rs:1 uses src/near/part.rs"]});
        assert_eq!(used(&files, "src/app"), expected, "{app}");
    }
}

#[test]
fn a_module_reaches_its_own_name_through_the_wildcard_of_its_parent() {
    for source in [
        "pub mod near { use super::*; pub fn go() { near::help(); } }\npub fn help() {}\n",
        "pub mod near { use super::*; pub fn go() { near::help(); } pub fn help() {} }\n",
    ] {
        let source = source.replace("near::help(); }", "near::run(); }");
        let source = source.replace("pub fn help", "pub fn run");
        library(&source).passes();
    }
}

#[test]
fn an_import_of_a_module_itself_brings_no_function_of_its_name() {
    let files = [
        ("src/lib.rs", "pub mod app;\npub mod parser;\n"),
        (
            "src/parser/mod.rs",
            "pub mod parse; pub use parse::parse;\n",
        ),
        (
            "src/parser/parse.rs",
            "pub fn parse() {} pub fn load() {}\n",
        ),
        (
            "src/app/mod.rs",
            "mod left; mod right; pub use right::told;\n",
        ),
        (
            "src/app/left.rs",
            "pub use crate::parser::parse::{self}; pub fn own() { super::right::other() }\n",
        ),
        (
            "src/app/right.rs",
            "pub use super::left::parse as told; pub fn other() {}\n",
        ),
    ];
    let consumer = compiled(&files);
    let through_the_left = |line: &&str| line.contains("uses src/app/left.rs");
    let found = consumer.located().into_iter().map(|(.., message)| message);
    let found = Vec::from_iter(found);
    let told = found.iter().map(String::as_str).filter(through_the_left);
    assert_eq!(told.count(), 0, "{found:?}");
    let expected = ["left", "mod", "right"];
    let expected = expected.map(|file| format!("src/app/{file}.rs:1 uses src/parser/parse.rs"));
    assert_eq!(
        used_outside(&consumer, "src/app"),
        json!({"src/parser": expected})
    );
}

#[test]
fn a_name_that_an_outside_wildcard_gives_is_known_beside_the_wildcard_of_an_enum() {
    let source = "use std::process::*;\npub enum Act { One, Two }\nuse Act::*;\n\
                  pub fn run() -> [Act; 2] { drop(ExitStatus::default()); [One, Two] }\n";
    library(source).passes();
}

#[test]
fn a_name_of_the_newest_prelude_is_known() {
    let source = "pub fn run<F: IntoFuture>(near: F) { let _ = IntoFuture::into_future(near); }\n\
         pub fn far(_: impl Future<Output = u8>) -> i32 { crate::b::value() }\n";
    rust(source).passes();
}

#[test]
fn a_macro_body_that_names_an_item_of_its_caller_uses_no_other_file() {
    let library = "#[macro_use] pub mod made;\npub mod app;\n";
    let app = "pub struct Helper;\nimpl Helper { pub fn new() {} }\npub fn help() {}\n\
         macro_rules! help { () => { () } }\npub fn run() { go!() }\n";
    for body in [
        "help()",
        "Helper::new()",
        "self::help()",
        "self::Helper::new()",
        "help!()",
    ] {
        let made = format!("#[macro_export]\nmacro_rules! go {{ () => {{ {body} }} }}\n");
        let files = [
            ("src/lib.rs", library),
            ("src/made/mod.rs", &made),
            ("src/app/mod.rs", app),
        ];
        assert_eq!(used(&files, "src/made"), json!({}), "{body}");
    }
}

#[test]
fn a_name_that_the_caller_gives_to_a_macro_body_counts_at_the_call() {
    let parts = "pub struct Helper;\nimpl Helper { pub fn new() { crate::made::base() } }\n\
         pub trait Make { fn make(); }\nimpl Make for Helper { fn make() {} }\n";
    for (body, app, edge) in GIVEN_TO_A_BODY {
        let made = format!(
            "#[macro_export]\nmacro_rules! go {{ () => {{ {body} }} }}\npub fn base() {{}}\n"
        );
        let app = format!("pub mod low;\n{app}\n");
        let files = [
            (
                "src/lib.rs",
                "pub mod made;\npub mod app;\npub mod parts;\n",
            ),
            ("src/made/mod.rs", &made),
            ("src/app/mod.rs", &app),
            ("src/app/low.rs", "pub fn run() { crate::made::base() }\n"),
            ("src/parts/mod.rs", parts),
        ];
        assert_eq!(used(&files, "src/made"), json!({}), "{body} in {app}");
        let outside = used(&files, "src/app");
        let told = outside["src/parts"].as_array();
        let told = told.and_then(|told| told.last()?.as_str());
        assert_eq!(told, edge, "{body} in {app}");
    }
}

#[test]
fn a_type_given_to_a_macro_counts_at_the_call_that_names_it() {
    let files = [
        (
            "src/lib.rs",
            "#[macro_use] mod low;\npub mod app;\npub mod parts;\n",
        ),
        (
            "src/low/mod.rs",
            "macro_rules! go { ($made:ty) => { <$made>::new() } }\n",
        ),
        (
            "src/app/mod.rs",
            "pub fn run() {\n go!(\n crate::parts::Helper) }\n",
        ),
        (
            "src/parts/mod.rs",
            "pub struct Helper;\nimpl Helper { pub fn new() {} }\n",
        ),
    ];
    assert_eq!(used(&files, "src/low"), json!({}));
    let expected = json!({
        "src/low": ["src/app/mod.rs:2 uses src/low/mod.rs"],
        "src/parts": ["src/app/mod.rs:3 uses src/parts/mod.rs"],
    });
    assert_eq!(used(&files, "src/app"), expected);
}

#[test]
fn an_import_of_an_item_that_a_foreign_macro_makes_hides_the_name_of_the_prelude() {
    let files = [
        ("src/lib.rs", "pub mod app;\npub mod made;\n"),
        (
            "src/made/mod.rs",
            "fore::same! { pub struct IntoFuture; }\nimpl IntoFuture { pub fn start() {} }\n",
        ),
        (
            "src/app/mod.rs",
            "use crate::made::IntoFuture;\npub fn run() { IntoFuture::start(); }\n",
        ),
    ];
    let expected = json!({"src/made": [
        "src/app/mod.rs:1 uses src/made/mod.rs",
        "src/app/mod.rs:2 uses src/made/mod.rs",
    ]});
    assert_eq!(used(&files, "src/app"), expected);
}

#[test]
fn a_macro_body_that_names_its_own_crate_counts_at_the_body() {
    let files = [
        (
            "src/lib.rs",
            "pub mod made;\npub mod app;\npub mod parts;\n",
        ),
        (
            "src/made/mod.rs",
            "#[macro_export]\nmacro_rules! go { () => { $crate::parts::help() } }\n",
        ),
        (
            "src/app/mod.rs",
            "use crate::parts::help;\npub fn run() { help(); crate::go!() }\n",
        ),
        ("src/parts/mod.rs", "pub fn help() {}\n"),
    ];
    let expected = json!({"src/parts": ["src/made/mod.rs:2 uses src/parts/mod.rs"]});
    assert_eq!(used(&files, "src/made"), expected);
}

#[test]
fn a_facade_before_generated_code_answers_for_the_names_it_opens() {
    let library = "pub mod made;\npub mod app;\npub mod inst;\n";
    let app = "use crate::inst::*;\npub fn run() { let _ = Op::And; }\n";
    for (inst, deep) in [
        ("pub mod deep;\npub use crate::made::Op;\n", ""),
        (
            "pub mod deep;\npub use self::deep::*;\n",
            "pub use crate::made::Op;\n",
        ),
    ] {
        let consumer = written(&[
            ("src/lib.rs", library),
            (
                "src/made/mod.rs",
                "include!(concat!(env!(\"OUT_DIR\"), \"/op.rs\"));\n",
            ),
            ("src/inst/mod.rs", inst),
            ("src/inst/deep.rs", deep),
            ("src/app/mod.rs", app),
        ]);
        let expected = json!({"src/inst": [
            "src/app/mod.rs:1 uses src/inst/mod.rs",
            "src/app/mod.rs:2 uses src/inst/mod.rs",
        ]});
        assert_eq!(used_outside(&consumer, "src/app"), expected, "{inst}");
    }
}

#[test]
fn a_foreign_macro_explains_attributes_of_its_own_item_only() {
    let item = "#[frob]\npub struct Near;\n#[frob]\npub fn run() {}\n";
    let cases: [(&str, &[usize]); 6] = [
        ("derive(custom::Own)", &[1, 4]),
        ("custom::own", &[4]),
        ("custom::own(1)", &[4]),
        ("derive(serde::Serialize)", &[2, 4]),
        ("derive(Default)", &[2, 4]),
        ("derive_const(Default)", &[2, 4]),
    ];
    for (applied, expected) in cases {
        let source = format!("#[{applied}]\n{item}");
        let consumer = written(&[("src/lib.rs", &source)]);
        consumer.external("rust: [std, custom, serde]");
        let found = consumer.located();
        let lines = found.iter().filter_map(|(_, line, _)| *line);
        assert_eq!(Vec::from_iter(lines), expected, "{found:?}");
    }
}
