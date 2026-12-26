use crate::structural_lint::tests::architecture::coupling::edges;
use crate::structural_lint::tests::architecture::dependency_rules::measured;
use crate::structural_lint::tests::architecture::{Consumer, INCOMPLETE, Language, messages};
use serde_json::{Value, json};

const CYCLES: &str = "file-cycle";
const BYPASS: &str = "entry-bypass";

type Files<'f> = [(&'f str, &'f str); 6];

struct Call<'c> {
    file: &'c str,
    back: &'c str,
}

const CALLER: Call<'_> = Call {
    file: "src/caller.rs",
    back: "pub fn back() -> u8 { super::caller::run() }\n",
};
const TAKER: Call<'_> = Call {
    file: "src/parser/taker.rs",
    back: "pub fn back() -> u8 { super::taker::limit() }\n",
};

fn uses(files: &Files<'_>, call: &Call<'_>, target: &str) -> bool {
    let closed = files.map(|(path, text)| match path == target {
        true => (path, format!("{text}{}", call.back)),
        false => (path, text.to_owned()),
    });
    let consumer = measured(Language::Rust, CYCLES, &closed);
    consumer.compiles("src/lib.rs", &[]);
    let found = consumer.lint();
    let found = messages(&found);
    let complete = found.iter().all(|message| !message.contains(INCOMPLETE));
    assert!(complete, "{found:?}");
    let used = format!("{}:1 uses {target}", call.file);
    found.iter().any(|message| message.contains(&used))
}

fn counted<'f>(files: &Files<'f>, call: &Call<'_>) -> Vec<&'f str> {
    let (directory, _) = call.file.rsplit_once('/').unwrap();
    let neighbours = files.iter().map(|(path, _)| *path).filter(|path| {
        let (owner, name) = path.rsplit_once('/').unwrap();
        owner == directory && *path != call.file && !matches!(name, "lib.rs" | "mod.rs")
    });
    neighbours
        .filter(|target| uses(files, call, target))
        .collect()
}

const FORWARD: &str = "pub use super::words::*;\npub use super::lexer::*;\n";
const BACKWARD: &str = "pub use super::lexer::*;\npub use super::words::*;\n";
const PARSE: &str = "pub fn run() -> u8 { super::facade::parse() }\n";
const RUN: &str = "pub fn run() -> u8 { super::facade::tools::run() }\n";
const FUNCTION: &str = "pub fn parse() -> u8 { 1 }\n";
const TOOLS: &str = "pub mod tools { pub fn run() -> u8 { 1 } }\n";
const NOTHING_CLOSED: &str = "pub fn other() -> u8 { 2 }\n";
const CLOSED_MODULE: &str =
    "mod parse { pub fn inner() -> u8 { 2 } }\npub fn other() -> u8 { parse::inner() }\n";
const CLOSED_FUNCTION: &str = "fn tools() -> u8 { 2 }\npub fn other() -> u8 { tools() }\n";
const CLOSED_IMPORT: &str = "use super::reader::tools;\npub fn other() -> u8 { tools::run() }\n";
const CLOSED_GLOB: &str = "use super::reader::*;\npub fn other() -> u8 { tools::run() }\n";

fn reexported<'f>([caller, facade, words, lexer, reader]: [&'f str; 5]) -> Files<'f> {
    [
        (
            "src/lib.rs",
            "pub mod caller; pub mod facade; pub mod lexer; pub mod reader; pub mod words;\n",
        ),
        ("src/caller.rs", caller),
        ("src/facade.rs", facade),
        ("src/words.rs", words),
        ("src/lexer.rs", lexer),
        ("src/reader.rs", reader),
    ]
}

// INVARIANT: I066
#[test]
fn a_closed_item_does_not_hide_an_open_one_of_its_name() {
    for (caller, facade, words, lexer, file) in [
        (PARSE, FORWARD, NOTHING_CLOSED, FUNCTION, "src/facade.rs"),
        (PARSE, FORWARD, CLOSED_MODULE, FUNCTION, "src/facade.rs"),
        (PARSE, BACKWARD, CLOSED_MODULE, FUNCTION, "src/facade.rs"),
        (RUN, FORWARD, CLOSED_FUNCTION, TOOLS, "src/lexer.rs"),
        (RUN, FORWARD, CLOSED_IMPORT, TOOLS, "src/lexer.rs"),
        (RUN, FORWARD, CLOSED_GLOB, TOOLS, "src/lexer.rs"),
    ] {
        let files = reexported([caller, facade, words, lexer, TOOLS]);
        assert_eq!(counted(&files, &CALLER), [file], "{files:?}");
    }
    let nothing_open = reexported([PARSE, FORWARD, CLOSED_MODULE, NOTHING_CLOSED, TOOLS]);
    measured(Language::Rust, CYCLES, &nothing_open)
        .fails("dependency analysis incomplete: unresolved Rust name facade::parse;");
}

#[test]
fn files_that_reexport_each_other_in_a_circle_keep_their_open_names() {
    let through_words = [
        RUN,
        "pub use super::words::*;\n",
        "pub use super::lexer::*;\n",
        "pub use super::facade::inner as tools;\npub mod inner { pub fn run() -> u8 { 1 } }\n",
        "",
    ];
    let past_a_function = [
        RUN,
        "pub use super::lexer::*;\n",
        "pub use super::reader::tools;\n",
        "pub use super::words::tools;\nfn tools() -> u8 { 2 }\npub fn other() -> u8 { tools() }\n",
        "pub use super::facade::*;\npub mod tools { pub fn run() -> u8 { 1 } }\n",
    ];
    for (texts, file) in [
        (through_words, "src/lexer.rs"),
        (past_a_function, "src/reader.rs"),
    ] {
        let files = reexported(texts);
        assert_eq!(counted(&files, &CALLER), [file], "{files:?}");
    }
}

const THROUGH_ENTRY: &str = "pub fn run() -> u8 { crate::parser::count() }\n";
const PAST_ENTRY: &str = "pub fn run() -> u8 { crate::parser::facade::count() }\n";
const EMPTY_MODULE: &str = "pub mod count {}\npub use super::lexer::count;\n";
const FILLED_MODULE: &str =
    "pub mod count { pub const LIMIT: u8 = 1; }\npub use super::lexer::count;\n";
const ENTRY: &str = "mod facade; mod lexer; mod taker;\npub use facade::count;\n";
const OPEN_ENTRY: &str = "pub mod facade; mod lexer; mod taker;\npub use facade::count;\n";
const NOTHING_TAKEN: &str = "pub fn limit() -> u8 { 1 }\n";
const LIMIT_TAKEN: &str = "pub fn limit() -> u8 { super::facade::count::LIMIT }\n";
const OPEN_FUNCTION: &str = "pub fn tools() -> u8 { 2 }\n";
const CALLED_TOOLS: &str = "pub fn run() -> u8 { super::facade::tools() }\n";

fn parser<'f>([call, entry, facade, taker]: [&'f str; 4]) -> Files<'f> {
    [
        ("src/lib.rs", "pub mod app; pub mod parser;\n"),
        ("src/app/mod.rs", call),
        ("src/parser/mod.rs", entry),
        ("src/parser/facade.rs", facade),
        ("src/parser/lexer.rs", "pub fn count() -> u8 { 1 }\n"),
        ("src/parser/taker.rs", taker),
    ]
}

fn used_outside(consumer: &Consumer) -> Value {
    let graph = edges(consumer, &["src/app", "--json"]);
    let graph: Value = serde_json::from_str(&graph).unwrap();
    graph["rules"][0]["outgoing"].clone()
}

// INVARIANT: I067
#[test]
fn an_open_module_does_not_hide_a_function_of_its_name() {
    let bypass = "uses src/parser/facade.rs inside src/parser past its entry src/parser/mod.rs";
    let filled = [THROUGH_ENTRY, ENTRY, FILLED_MODULE, LIMIT_TAKEN];
    for (texts, file, expected) in [
        (
            [THROUGH_ENTRY, ENTRY, EMPTY_MODULE, NOTHING_TAKEN],
            "src/parser/mod.rs",
            None,
        ),
        (filled, "src/parser/mod.rs", None),
        (
            [PAST_ENTRY, OPEN_ENTRY, EMPTY_MODULE, NOTHING_TAKEN],
            "src/parser/facade.rs",
            Some(bypass),
        ),
    ] {
        let consumer = measured(Language::Rust, BYPASS, &parser(texts));
        consumer.compiles("src/lib.rs", &[]);
        let found = consumer.lint();
        let found = messages(&found);
        let named = found.first().and_then(|message| message.split(';').next());
        assert_eq!((found.len(), named), (expected.iter().len(), expected));
        let used = json!({"src/parser": [format!("src/app/mod.rs:1 uses {file}")]});
        assert_eq!(used_outside(&consumer), used, "{texts:?}");
    }
    assert_eq!(counted(&parser(filled), &TAKER), ["src/parser/facade.rs"]);
    for (call, file) in [(CALLED_TOOLS, "src/facade.rs"), (RUN, "src/lexer.rs")] {
        let apart = reexported([call, FORWARD, OPEN_FUNCTION, TOOLS, NOTHING_CLOSED]);
        assert_eq!(counted(&apart, &CALLER), [file], "{call}");
    }
}
