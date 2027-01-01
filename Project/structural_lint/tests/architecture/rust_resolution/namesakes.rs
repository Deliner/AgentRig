use crate::structural_lint::tests::architecture::coupling::edges;
use crate::structural_lint::tests::architecture::dependency_rules::measured;
use crate::structural_lint::tests::architecture::{Consumer, INCOMPLETE, Language, messages};
use serde_json::{Value, json};
use std::thread;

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
const FACADE: Call<'_> = Call {
    file: "src/facade.rs",
    back: "pub fn back() -> u8 { super::facade::inside() }\n",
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
const TAKE: &str = "use super::facade::tools;\npub fn run() -> u8 { tools::run() }\n";
const TAKE_PARSE: &str = "use super::facade::parse; pub fn run() -> u8 { parse() }\n";
const CALLED_INSIDE: &str = "pub fn inside() -> u8 { self::parse() }\n\
    pub use super::words::*;\npub use super::lexer::*;\n";
const FUNCTION: &str = "pub fn parse() -> u8 { 1 }\n";
const TOOLS: &str = "pub mod tools { pub fn run() -> u8 { 1 } }\n";
const NOTHING_CLOSED: &str = "pub fn other() -> u8 { 2 }\n";
const READER: &str = "pub mod tools { pub fn run() -> u8 { 3 } }\npub fn parse() -> u8 { 3 }\n";
const PRIVATE_PARSE: &str = "fn parse() -> u8 { 2 }\npub fn other() -> u8 { parse() }\n";
const IMPORTED_PARSE: &str = "use super::reader::parse;\npub fn other() -> u8 { parse() }\n";
const GLOBBED_PARSE: &str = "use super::reader::*;\npub fn other() -> u8 { parse() }\n";
const CLOSED_MODULE: &str =
    "mod parse { pub fn inner() -> u8 { 2 } }\npub fn other() -> u8 { parse::inner() }\n";
const CLOSED_TOOLS: &str =
    "mod tools { pub fn inner() -> u8 { 2 } }\npub fn other() -> u8 { tools::inner() }\n";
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

pub fn used_outside(consumer: &Consumer, directory: &str) -> Value {
    let graph = edges(consumer, &[directory, "--json"]);
    let graph: Value = serde_json::from_str(&graph).unwrap();
    graph["rules"][0]["outgoing"].clone()
}

fn counts_only_on(files: &Files<'_>, file: &str) {
    assert_eq!(counted(files, &CALLER), [file], "{files:?}");
    let moved = files.map(|(path, text)| match path == CALLER.file {
        true => ("src/caller/mod.rs", text),
        false => (path, text),
    });
    let [_, (_, caller), ..] = files;
    let lines = 1..=caller.lines().count();
    let used = lines.map(|line| format!("src/caller/mod.rs:{line} uses {file}"));
    let used = json!({"src": Vec::from_iter(used)});
    let consumer = measured(Language::Rust, CYCLES, &moved);
    consumer.compiles("src/lib.rs", &[]);
    assert_eq!(used_outside(&consumer, "src/caller"), used, "{files:?}");
}

const LEXER: &str = "src/lexer.rs";
const BESIDE_PARSE: [&str; 5] = [
    NOTHING_CLOSED,
    CLOSED_MODULE,
    PRIVATE_PARSE,
    IMPORTED_PARSE,
    GLOBBED_PARSE,
];
const BESIDE_TOOLS: [&str; 5] = [
    NOTHING_CLOSED,
    CLOSED_TOOLS,
    CLOSED_FUNCTION,
    CLOSED_IMPORT,
    CLOSED_GLOB,
];
const CLOSED_BESIDE_OPEN: [([[&str; 2]; 3], [&str; 5], &str, &str); 2] = [
    (
        [[PARSE, FORWARD], [PARSE, BACKWARD], [TAKE_PARSE, FORWARD]],
        BESIDE_PARSE,
        FUNCTION,
        FACADE.file,
    ),
    (
        [[RUN, FORWARD], [RUN, BACKWARD], [TAKE, FORWARD]],
        BESIDE_TOOLS,
        TOOLS,
        LEXER,
    ),
];
const TOOLS_APART: &[(&str, &str)] = &[
    (
        "src/parser/mod.rs",
        "pub mod facade; mod lexer; mod words;\n",
    ),
    ("src/parser/facade.rs", FORWARD),
    ("src/parser/words.rs", CLOSED_FUNCTION),
    ("src/parser/lexer.rs", "pub mod tools;\n"),
    ("src/parser/lexer/tools.rs", "pub fn run() -> u8 { 1 }\n"),
];

// INVARIANT: I066
#[test]
fn a_closed_item_does_not_hide_an_open_one_of_its_name() {
    thread::scope(|scope| {
        for (calls, closed, lexer, file) in CLOSED_BESIDE_OPEN {
            for [caller, facade] in calls {
                scope.spawn(move || {
                    for words in closed {
                        let files = reexported([caller, facade, words, lexer, READER]);
                        counts_only_on(&files, file);
                    }
                });
            }
        }
    });
    for words in BESIDE_PARSE {
        let files = reexported([PARSE, CALLED_INSIDE, words, FUNCTION, READER]);
        assert_eq!(counted(&files, &FACADE), [LEXER], "{words}");
    }
    let app = "pub fn run() -> u8 { crate::parser::facade::tools::run() }\n";
    let used = json!({"src/parser/lexer": ["src/app/mod.rs:1 uses src/parser/lexer/tools.rs"]});
    assert_eq!(outgoing(app, TOOLS_APART), used);
    for (caller, words, unknown) in [
        (PARSE, CLOSED_MODULE, "super::facade::parse"),
        (TAKE_PARSE, CLOSED_MODULE, "super::facade::parse"),
        (RUN, CLOSED_TOOLS, "super::facade::tools::run"),
        (TAKE, CLOSED_TOOLS, "super::facade::tools"),
    ] {
        let nothing_open = reexported([caller, FORWARD, words, NOTHING_CLOSED, READER]);
        measured(Language::Rust, CYCLES, &nothing_open).fails(&format!(
            "dependency analysis incomplete: unresolved Rust name {unknown};"
        ));
    }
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
    let back_to_its_own_line = [
        RUN,
        "pub use super::words::tools;\npub use super::reader::*;\n",
        "pub use super::facade::*;\npub use super::lexer::*;\n",
        TOOLS,
        "pub mod tools { pub fn run() -> u8 { 2 } }\n",
    ];
    let disputed_on_the_way = [
        RUN,
        FORWARD,
        "pub use super::facade::*;\nuse super::reader::*;\n",
        TOOLS,
        "pub enum tools {} impl tools { pub fn run() -> u8 { 2 } }\n",
    ];
    for (texts, file) in [
        (disputed_on_the_way, "src/lexer.rs"),
        (through_words, "src/lexer.rs"),
        (past_a_function, "src/reader.rs"),
        (back_to_its_own_line, "src/lexer.rs"),
    ] {
        let files = reexported(texts);
        counts_only_on(&files, file);
    }
}

const THROUGH_ENTRY: &str = "pub fn run() -> u8 { crate::parser::count() }\n";
const LIMIT_THROUGH_ENTRY: &str = "pub fn run() -> u8 { crate::parser::count::LIMIT }\n";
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

const MODULE_AND_FUNCTION: &str = "pub fn limit() -> u8 { crate::parser::facade::count::LIMIT }\n\
    pub fn run() -> u8 { crate::parser::facade::count() }\n\
    pub fn entered() -> u8 { crate::parser::count() }\n";
const MODULE_IN_ITS_FILE: &[(&str, &str)] = &[
    (
        "src/parser/mod.rs",
        "pub mod facade; mod lexer;\npub use facade::count;\n",
    ),
    (
        "src/parser/facade.rs",
        "pub mod count;\npub use super::lexer::count;\n",
    ),
    ("src/parser/facade/count.rs", "pub const LIMIT: u8 = 1;\n"),
    ("src/parser/lexer.rs", "pub fn count() -> u8 { 1 }\n"),
];

const BYPASSED: &str = "src/app/mod.rs:Some(1): uses src/parser/facade.rs inside src/parser \
    past its entry src/parser/mod.rs";

const FROM_OUTSIDE: [([&str; 4], &str, Option<&str>); 4] = [
    (
        [THROUGH_ENTRY, ENTRY, EMPTY_MODULE, NOTHING_TAKEN],
        "src/parser/mod.rs",
        None,
    ),
    (
        [THROUGH_ENTRY, ENTRY, FILLED_MODULE, LIMIT_TAKEN],
        "src/parser/mod.rs",
        None,
    ),
    (
        [LIMIT_THROUGH_ENTRY, ENTRY, FILLED_MODULE, NOTHING_TAKEN],
        "src/parser/facade.rs",
        Some(BYPASSED),
    ),
    (
        [PAST_ENTRY, OPEN_ENTRY, EMPTY_MODULE, NOTHING_TAKEN],
        "src/parser/facade.rs",
        Some(BYPASSED),
    ),
];

fn reported(consumer: &Consumer) -> Vec<String> {
    let found = consumer.located().into_iter();
    let found = found.map(|(path, line, message)| {
        let named = message.split(';').next().unwrap();
        format!("{path}:{line:?}: {named}")
    });
    Vec::from_iter(found)
}

// INVARIANT: I068
#[test]
fn an_open_module_does_not_hide_a_function_of_its_name() {
    for (texts, file, expected) in FROM_OUTSIDE {
        let consumer = measured(Language::Rust, BYPASS, &parser(texts));
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(reported(&consumer), Vec::from_iter(expected));
        let used = json!({"src/parser": [format!("src/app/mod.rs:1 uses {file}")]});
        assert_eq!(used_outside(&consumer, "src/app"), used, "{texts:?}");
    }
    let filled = parser([THROUGH_ENTRY, ENTRY, FILLED_MODULE, LIMIT_TAKEN]);
    assert_eq!(counted(&filled, &TAKER), ["src/parser/facade.rs"]);
    for (call, facade, file) in [
        (CALLED_TOOLS, FORWARD, "src/facade.rs"),
        (CALLED_TOOLS, BACKWARD, "src/facade.rs"),
        (RUN, FORWARD, "src/lexer.rs"),
        (RUN, BACKWARD, "src/lexer.rs"),
    ] {
        let apart = reexported([call, facade, OPEN_FUNCTION, TOOLS, NOTHING_CLOSED]);
        counts_only_on(&apart, file);
    }
    let used = json!({
        "src/parser/facade": ["src/app/mod.rs:1 uses src/parser/facade/count.rs"],
        "src/parser": [
            "src/app/mod.rs:2 uses src/parser/facade.rs",
            "src/app/mod.rs:3 uses src/parser/mod.rs",
        ],
    });
    assert_eq!(outgoing(MODULE_AND_FUNCTION, MODULE_IN_ITS_FILE), used);
}

pub(super) fn outgoing(app: &str, directory: &[(&str, &str)]) -> Value {
    outgoing_of("pub mod app; pub mod parser;\n", app, directory)
}

pub(super) fn outgoing_of(library: &str, app: &str, directories: &[(&str, &str)]) -> Value {
    let files = [("src/lib.rs", library), ("src/app/mod.rs", app)];
    let files = [&files, directories].concat();
    let consumer = measured(Language::Rust, CYCLES, &files);
    consumer.compiles("src/lib.rs", &[]);
    consumer.passes();
    used_outside(&consumer, "src/app")
}

#[test]
fn a_function_is_never_the_name_before_colons() {
    let named =
        "pub fn u32(bytes: [u8; 4]) -> u32 { bytes[0].into() }\npub fn core() -> usize { 1 }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    for (app, expected) in [
        (
            "pub fn u32(bytes: [u8; 4]) -> u32 { u32::from_le_bytes(bytes) }\n",
            json!({}),
        ),
        (
            "fn core() -> usize { core::mem::size_of::<u8>() } pub fn run() -> usize { core() }\n",
            json!({}),
        ),
        (
            "use crate::parser::u32; pub fn run() -> u32 { u32([0; 4]) + u32::from_le_bytes([1; 4]) }\n",
            used.clone(),
        ),
        (
            "use crate::parser::core; pub fn run() -> usize { core() + core::mem::size_of::<u8>() }\n",
            used.clone(),
        ),
        (
            "pub fn run() -> u32 { use crate::parser::u32; u32([0; 4]) + u32::from_le_bytes([1; 4]) }\n",
            used,
        ),
    ] {
        let found = outgoing(app, &[("src/parser/mod.rs", named)]);
        assert_eq!(found, expected, "{app}");
    }
}

#[test]
fn a_closed_type_does_not_hide_a_function_behind_a_wildcard() {
    let directory = [
        ("src/parser/mod.rs", "pub mod facade; mod lexer;\n"),
        (
            "src/parser/facade.rs",
            "enum tools {}\npub use super::lexer::*;\n",
        ),
        (
            "src/parser/lexer.rs",
            "pub mod tools {}\npub fn tools() -> u8 { 1 }\n",
        ),
    ];
    let app = "pub fn run() -> u8 { crate::parser::facade::tools() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/facade.rs"]});
    assert_eq!(outgoing(app, &directory), used);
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
