use super::project::compiled;
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::rust_resolution::used_outside;
use serde_json::{Value, json};

const ASK: &str = "src/ask/mod.rs";
const CONFIG: &str = "pub struct Config; pub struct Other;
impl Config { pub fn new() -> Self { Config } }
pub fn load() -> Config { Config }
pub fn save(_: Config) {}
";

fn used(files: &[(&str, &str)]) -> Value {
    let consumer = compiled(files);
    consumer.passes();
    used_outside(&consumer, "src/ask")
}

fn lines(numbers: &[usize], file: &str) -> Value {
    let uses = numbers
        .iter()
        .map(|line| format!("{ASK}:{line} uses {file}"));
    json!(Vec::from_iter(uses))
}

#[test]
fn a_word_given_to_a_foreign_macro_hides_no_module_that_a_wildcard_opens() {
    let ask = "use crate::prelude::*;\n\
               pub fn run() {\nlet config = config::load();\n\
               let _ = fore::json!(config);\nconfig::save(config); }\n";
    let files = [
        (
            "src/lib.rs",
            "pub mod ask; pub mod config; pub mod prelude;\n",
        ),
        ("src/config/mod.rs", CONFIG),
        ("src/prelude/mod.rs", "pub use crate::config;\n"),
        (ASK, ask),
    ];
    let expected = json!({
        "src/config": lines(&[3, 5], "src/config/mod.rs"),
        "src/prelude": lines(&[1], "src/prelude/mod.rs"),
    });
    assert_eq!(used(&files), expected);
}

#[test]
fn a_type_listed_in_a_foreign_macro_among_items_still_begins_a_path() {
    let ask = "use crate::config::*;\nfore::checked!(Config, Other);\n\
               pub fn run() { let _ =\nConfig::new(); }\n";
    let files = [
        ("src/lib.rs", "pub mod ask; pub mod config;\n"),
        ("src/config/mod.rs", CONFIG),
        (ASK, ask),
    ];
    let expected = json!({"src/config": lines(&[1, 4], "src/config/mod.rs")});
    assert_eq!(used(&files), expected);
}

const READER: &str = "pub struct Reader; impl Reader { pub fn new() -> Self { Reader } }\n";

#[test]
fn an_own_module_named_as_the_standard_library_adds_no_name_to_it() {
    for path in ["crate::core::io::Reader", "super::core::io::Reader"] {
        let ask =
            format!("use {path};\npub fn run() {{\nuse std::io::*;\nlet _ = Reader::new(); }}\n");
        let files = [
            ("src/lib.rs", "pub mod ask; pub mod core;\n"),
            ("src/core/mod.rs", "pub mod io;\n"),
            ("src/core/io/mod.rs", READER),
            (ASK, &ask),
        ];
        let expected = json!({"src/core/io": lines(&[1, 4], "src/core/io/mod.rs")});
        assert_eq!(used(&files), expected, "{path}");
    }
}

#[test]
fn a_path_from_an_own_module_named_as_another_crate_adds_no_name_to_that_crate() {
    let ask = "use fore::*;\npub fn run() {\nlet _ = std::fs::read(\"a\"); }\n";
    let own = [
        "pub fn go() -> usize { crate::fore::fore::std::own() }\n",
        "use crate::fore::fore;\npub fn go() -> usize { fore::std::own() }\n",
        "use crate::fore::{fore as fore};\npub fn go() -> usize { fore::std::own() }\n",
        "pub mod fore { pub mod std { pub fn own() -> usize { 2 } } }\n\
         pub fn go() -> usize { self::fore::std::own() }\n",
    ];
    for own in own {
        let files = [
            ("src/lib.rs", "pub mod ask; pub mod fore; pub mod own;\n"),
            (
                "src/fore/mod.rs",
                "pub mod fore { pub mod std { pub fn own() -> usize { 2 } } }\n",
            ),
            ("src/own/mod.rs", own),
            (ASK, ask),
        ];
        let found = banned(&compiled(&files), &["std::fs::read"]);
        assert_eq!(found, ["3 std::fs::read"], "{own}");
    }
}

#[test]
fn an_import_asked_for_a_value_and_then_for_a_module_is_no_circle() {
    let opened = "pub mod parse;\npub use crate::parse::parse;\n";
    let kept = "pub mod parse;\nuse crate::parse::parse;\npub fn go() { parse(); }\n";
    let near = "pub mod parse;\npub use crate::near::parse::parse;\n";
    let shown = "pub use crate::own::parse;\n";
    let cases = [
        (
            "pub use own::parse;",
            opened,
            "crate::parse()",
            "src/lib.rs",
        ),
        (
            "pub use own::parse;",
            kept,
            "crate::parse::parse()",
            "src/own/parse/mod.rs",
        ),
        (
            "pub mod near;",
            near,
            "crate::near::parse()",
            "src/near/mod.rs",
        ),
    ];
    for (line, own, call, file) in cases {
        let library = format!("pub mod ask; pub mod own; {line}\n");
        let ask = format!("pub fn run() {{ {call}; }}\n");
        let mut files = vec![
            ("src/lib.rs", library.as_str()),
            ("src/own/mod.rs", own),
            ("src/own/parse/mod.rs", "pub fn parse() {}\n"),
            (ASK, &ask),
        ];
        files.extend(line.contains("near").then_some(("src/near/mod.rs", shown)));
        let found = used(&files);
        let counted = found.to_string();
        assert!(counted.contains(file), "{library}{own}{ask}{counted}");
    }
}

const MADE: &str =
    "fore::same! { pub struct Flags; impl Flags { pub fn new() -> Self { Flags } } }\n";
const TYPES: &str = "pub struct Flags; pub struct Other;\n";

#[test]
fn an_import_of_an_item_that_a_foreign_macro_makes_hides_the_namesake_of_a_wildcard() {
    let at_the_top = "use crate::types::*;\nuse crate::made::Flags;\n\
                      pub fn run(_: Other) { let _ =\nFlags::new(); }\n";
    let in_a_block = "use crate::types::*;\npub fn run(_: Other) {\nuse crate::made::Flags;\n\
                      let _ =\nFlags::new(); }\n";
    for (ask, made) in [(at_the_top, [2, 4]), (in_a_block, [3, 5])] {
        let files = [
            ("src/lib.rs", "pub mod ask; pub mod made; pub mod types;\n"),
            ("src/made/mod.rs", MADE),
            ("src/types/mod.rs", TYPES),
            (ASK, ask),
        ];
        let expected = json!({
            "src/made": lines(&made, "src/made/mod.rs"),
            "src/types": lines(&[1], "src/types/mod.rs"),
        });
        assert_eq!(used(&files), expected, "{ask}");
    }
}

#[test]
fn a_wildcard_nearer_than_the_import_of_a_made_item_keeps_its_own_namesake() {
    let ask = "use crate::made::Flags;\npub fn run(_: Flags) {\nuse crate::types::*;\n\
               fn take(_: Other) {}\nlet _ =\nFlags::of(); }\n";
    let types =
        "pub struct Flags; pub struct Other;\nimpl Flags { pub fn of() -> Self { Flags } }\n";
    let files = [
        ("src/lib.rs", "pub mod ask; pub mod made; pub mod types;\n"),
        ("src/made/mod.rs", MADE),
        ("src/types/mod.rs", types),
        (ASK, ask),
    ];
    let expected = json!({
        "src/made": lines(&[1], "src/made/mod.rs"),
        "src/types": lines(&[3, 6], "src/types/mod.rs"),
    });
    assert_eq!(used(&files), expected);
}

#[test]
fn an_import_of_an_outside_module_hides_the_own_one_that_a_wildcard_opens() {
    let hub = "pub mod fs; pub mod tools; pub struct Other;\n";
    let files = |line: &'static str| {
        let own = "pub fn read(_: &str) {}\npub fn go() {}\n";
        [
            ("src/lib.rs", "pub mod ask; pub mod hub;\n"),
            ("src/hub/mod.rs", hub),
            ("src/hub/fs/mod.rs", own),
            ("src/hub/tools/mod.rs", own),
            (ASK, line),
        ]
    };
    let expected = json!({"src/hub": lines(&[1], "src/hub/mod.rs")});
    let standard =
        "use crate::hub::*;\nuse std::fs;\npub fn run(_: Other) {\nlet _ = fs::read(\"a\"); }\n";
    let foreign = "use crate::hub::*;\nuse fore::tools;\npub fn run(_: Other) {\ntools::go(); }\n";
    for ask in [standard, foreign] {
        assert_eq!(used(&files(ask)), expected, "{ask}");
    }
    let found = banned(&compiled(&files(standard)), &["std::fs::read"]);
    assert_eq!(found, ["4 std::fs::read"]);
}

#[test]
fn a_macro_called_among_items_is_the_last_one_written_before_the_call() {
    let go = "macro_rules! go { ($name:ident) => { pub struct $name; } }\n";
    let ask = "#[macro_use] #[path = \"../far/mod.rs\"] mod far;\ngo!(One);\n\
               #[macro_use] #[path = \"../near/mod.rs\"] mod near;\ngo!(Two);\n";
    let files = [
        ("src/lib.rs", "pub mod ask;\n"),
        (ASK, ask),
        ("src/far/mod.rs", go),
        ("src/near/mod.rs", go),
    ];
    let expected = json!({
        "src/far": lines(&[2], "src/far/mod.rs"),
        "src/near": lines(&[4], "src/near/mod.rs"),
    });
    assert_eq!(used(&files), expected);
}
