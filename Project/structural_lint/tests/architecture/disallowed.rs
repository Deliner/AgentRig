use super::{Consumer, Language, declared, described, rust};

const POLICY: &str = "      disallowed:
        - path: std::fs
          reason: filesystem access belongs to the owner
          replacement: crate::b
          allow: ['src/b/**']
";
const REASON: &str = "is disallowed here: filesystem access belongs to the owner; use crate::b";
const METHOD_CALLS: &str =
    "pub fn run(path: &std::path::Path, world: &str) -> std::io::Result<i32> {
    let _ = path.canonicalize()?;
    let _ = path
        .metadata()
        .map_err(Into::into)?;
    let _ = path.metadata().map_err(std::io::Error::other)?;
    let _ = path.metadata().ok();
    let _ = path.canonicalize();
    if let Ok(found) = path.metadata() {}
    let _ = world.metadata(1)?;
    let _ = path.read_link()?;
    assert!(path.starts_with(path.canonicalize()?));
    assert!(path.metadata().is_ok());
    assert!(path.metadata().map_err(Into::into)?.is_file());
    Ok(0)
}
";
const BROKEN: [(&str, &str); 9] = [
    (
        "allow: ['src/b/**']",
        "allow: ['src/b/**']\n          methods: ['']",
    ),
    (
        "allow: ['src/b/**']",
        "allow: ['src/b/**']\n          methods: [path.exists]",
    ),
    ("path: std::fs", "path: 'std::*'"),
    ("path: std::fs", "path: os.path"),
    (
        "reason: filesystem access belongs to the owner",
        "reason: ''",
    ),
    ("replacement: crate::b", "replacement: ''"),
    ("allow: ['src/b/**']", "allow: ['../b/**']"),
    ("allow: ['src/b/**']", "allow: ['src/[b/**']"),
    ("allow: ['src/b/**']", "allow: []\n          extra: true"),
];

fn policed(policy: &str) -> Consumer {
    let consumer = Consumer::new(Language::Rust);
    consumer.write("src/a/fs.rs", "pub fn local() -> i32 { 1 }\n");
    consumer.source(
        "pub mod fs;\npub fn run() -> i32 {\n    let _ = std::fs::read_to_string(\"x\");\n    \
         fs::local() + crate::b::value()\n}\n",
    );
    consumer.target("pub fn value() -> i32 { std::fs::metadata(\"x\").is_ok() as i32 }\n");
    consumer.contract("src/a");
    consumer.configure(
        "rust_roots: [src/lib.rs]\n",
        &format!("rust_roots: [src/lib.rs]\n{policy}"),
    );
    consumer
}

// DECISION: D105
#[test]
fn disallowed_paths_flag_references_outside_allowed_files() {
    let message = format!("`std::fs::read_to_string` {REASON}");
    assert_eq!(
        policed(POLICY).located(),
        [("src/a/mod.rs".to_owned(), Some(3), message)]
    );
    assert!(described()["architecture"].get("disallowed").is_some());
}

// DECISION: D105
#[test]
fn a_disallowed_path_is_found_beside_an_import_named_as_its_crate() {
    let banned = POLICY.replace("std::fs", "log::Level");
    let settings = format!("rust_roots: [src/lib.rs]\n{banned}");
    let named = |path: &str| format!("`{path}` {REASON}");
    for (external, source, expected) in [
        (
            "[std, log]",
            "use log::{log, Level};\npub fn run() { log!(Level::Info, \"yes\"); }\n",
            vec![(1, named("log::Level")), (2, named("log::Level::Info"))],
        ),
        (
            "[std, log]",
            "use log::log;\npub fn run() { log!(log::Level::Info, \"yes\"); }\n",
            vec![(2, named("log::Level::Info"))],
        ),
        (
            "[std, log]",
            "use log::log;\nuse log::Level as Kind;\npub fn run() { log!(Kind::Info, \"yes\"); }\n",
            vec![(2, named("log::Level")), (3, named("log::Level::Info"))],
        ),
        (
            "[std, log, tracing]",
            "use tracing::log;\nuse ::log::Record;\npub fn run(_: Record) { log!(log::Level::Info, \"yes\"); }\n",
            Vec::new(),
        ),
    ] {
        let consumer = declared(external, source);
        consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
        let file = || "src/a/mod.rs".to_owned();
        let expected = expected.into_iter();
        let expected = expected.map(|(line, message)| (file(), Some(line), message));
        assert_eq!(consumer.located(), Vec::from_iter(expected), "{source}");
    }
}

#[test]
fn a_line_that_names_one_path_as_a_type_and_as_a_value_is_reported_once() {
    let banned = POLICY.replace("std::fs", "std::num::Wrapping");
    let settings = format!("rust_roots: [src/lib.rs]\n{banned}");
    for (path, problem) in [
        (
            "std::num::Wrapping",
            format!("`std::num::Wrapping` {REASON}"),
        ),
        (
            "self::missing",
            "dependency analysis incomplete: unresolved Rust name a::missing; imported, \
             generated or lexical bindings require analysis"
                .to_owned(),
        ),
    ] {
        let consumer = rust(&format!(
            "pub fn one() {{ let _: {path}<u8> = {path}(1); }}\n"
        ));
        consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
        let found = [("src/a/mod.rs".to_owned(), Some(1), problem)];
        assert_eq!(consumer.located(), found, "{path}");
    }
}

const EXCLUDED: [(&str, &str, Option<usize>); 6] = [
    (
        "#[cfg(any(unix, test))]",
        "#[cfg(any(unix, /* or */ test,),)]",
        None,
    ),
    ("#[cfg(unix)]", "#[cfg(not(unix))]", Some(7)),
    ("#[cfg(unix)] #[allow(unused)]", "#[cfg(windows)]", Some(7)),
    ("#[cfg(feature = \"own\")]", "#[cfg(feature=\"own\")]", None),
    ("#[cfg(test)]", "#[cfg(not(test))]", None),
    ("#[cfg(not(test))]", "#[cfg(test)]", Some(7)),
];

// DECISION: D105
#[test]
fn a_disallowed_path_is_found_where_an_excluding_condition_declares_its_name() {
    let banned = POLICY.replace("std::fs", "std::fs::File::open");
    let settings = format!("rust_roots: [src/lib.rs]\n{banned}");
    for (import, declaration, line) in EXCLUDED {
        let consumer = rust(&format!(
            "{import}\nuse std::fs::File;\n{declaration}\nstruct File;\n\
             {declaration}\nimpl File {{ fn open(_: &str) -> Result<u8, u8> {{ Ok(1) }} }}\n\
             pub fn run() -> bool {{ File::open(\"a\").is_ok() }}\n"
        ));
        consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
        let message = format!("`std::fs::File::open` {REASON}");
        let found = line.map(|line| ("src/a/mod.rs".to_owned(), Some(line), message));
        assert_eq!(consumer.located(), Vec::from_iter(found), "{import}");
    }
}

// DECISION: D105
#[test]
fn a_macro_that_a_wildcard_brings_is_named_by_its_crate() {
    let source = "use alloc::vec;\npub fn run() -> usize { vec![1u8].len() }\n\
        pub mod inner { use super::*;\npub fn run() -> usize { vec![1u8].len() } }\n";
    for (path, lines) in [("alloc::vec", vec![1, 2, 4]), ("std::vec", Vec::new())] {
        let consumer = declared("[std, alloc]", source);
        let library = "extern crate alloc;\npub mod a;\npub mod b;\n";
        consumer.write("src/lib.rs", library);
        consumer.compiles("src/lib.rs", &[]);
        let banned = POLICY.replace("std::fs", path);
        let settings = format!("rust_roots: [src/lib.rs]\n{banned}");
        consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
        let found = lines.into_iter().map(|line| {
            let message = format!("`{path}` {REASON}");
            ("src/a/mod.rs".to_owned(), Some(line), message)
        });
        assert_eq!(consumer.located(), Vec::from_iter(found), "{path}");
    }
}

// DECISION: D105
#[test]
fn a_disallowed_function_is_no_macro_of_its_name() {
    let consumer = rust(
        "use std::fs::write;\npub fn save(text: &str) { let _ = write(\"a\", text); }\n\
         pub fn line(text: &mut Vec<u8>) { use std::io::Write; let _ = write!(text, \"a\"); }\n\
         pub mod inner { use super::*; use std::fmt::Write;\n\
         pub fn run(mut text: String) { let _ = write!(text, \"a\"); save(&text); } }\n",
    );
    consumer.compiles("src/lib.rs", &[]);
    let banned = POLICY.replace("std::fs", "std::fs::write");
    let settings = format!("rust_roots: [src/lib.rs]\n{banned}");
    consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
    let message = format!("`std::fs::write` {REASON}");
    let found = [("src/a/mod.rs".to_owned(), Some(1), message)];
    assert_eq!(consumer.located(), found);
}

// DECISION: D105
#[test]
fn a_type_that_shares_its_name_with_an_external_macro_is_no_disallowed_path() {
    let banned = POLICY.replace("std::fs", "std::matches::size");
    let settings = format!("rust_roots: [src/lib.rs]\n{banned}");
    for (import, declaration) in [("", ""), ("#[cfg(unix)]", ""), ("", "#[cfg(not(windows))]")] {
        let consumer = rust(&format!(
            "{import} pub use std::matches;\n{declaration} pub struct matches;\n\
             {declaration} impl matches {{ fn size() -> u8 {{ 1 }} }}\n\
             pub fn run() -> u8 {{ matches::size() }}\n"
        ));
        consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
        assert_eq!(consumer.located(), [], "{import} {declaration}");
    }
}

#[test]
fn disallowed_methods_flag_bare_calls_whose_errors_propagate() {
    let consumer = rust(METHOD_CALLS);
    consumer.target(&METHOD_CALLS.replace("run", "value"));
    let methods =
        format!("rust_roots: [src/lib.rs]\n{POLICY}          methods: [canonicalize, metadata]\n");
    consumer.configure("rust_roots: [src/lib.rs]\n", &methods);
    let expected = [
        (2, "canonicalize"),
        (4, "metadata"),
        (12, "canonicalize"),
        (14, "metadata"),
    ]
    .map(|(line, method)| {
        let message = format!("`.{method}()` with its error propagated {REASON}");
        ("src/a/mod.rs".to_owned(), Some(line), message)
    });
    assert_eq!(consumer.located(), expected);
    let fields = described()["architecture"]["disallowed"].to_string();
    assert!(fields.contains("methods"), "{fields}");
}

// DECISION: D105
#[test]
fn disallowed_config_check_rejects_invalid_entries() {
    for (from, to) in BROKEN {
        policed(&POLICY.replacen(from, to, 1)).invalid();
    }
}

// DECISION: D105
#[test]
fn a_module_that_a_block_opens_is_no_disallowed_crate() {
    let consumer = rust(
        "use std::env;\npub fn one() -> usize { env::args().count() }\n\
         pub fn run() -> u8 { use crate::b::*; env::args() }\n",
    );
    consumer.target("pub mod env { pub fn args() -> u8 { 1 } }\n");
    consumer.compiles("src/lib.rs", &[]);
    let banned = POLICY.replace("std::fs", "std::env::args");
    let settings = format!("rust_roots: [src/lib.rs]\n{banned}");
    consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
    let message = format!("`std::env::args` {REASON}");
    let found = [("src/a/mod.rs".to_owned(), Some(2), message)];
    assert_eq!(consumer.located(), found);
}

const BEHIND_A_WILDCARD: [(&str, &str); 10] = [
    ("use std::process::*;\npub fn run() -> u32 { id() }", "2 id"),
    (
        "use std::process::*;\npub fn run() -> fn() -> u32 { id }",
        "2 id",
    ),
    (
        "use std::process::*;\npub fn run() -> Vec<u32> { vec![id()] }",
        "2 id",
    ),
    (
        "use std::process::*;\npub fn run(code: ExitCode) { drop(code) }",
        "2 ExitCode",
    ),
    (
        "use std::process::*;\npub fn run() -> Option<ExitCode> { None }",
        "2 ExitCode",
    ),
    ("pub fn run() -> u32 {\nuse std::process::*; id() }", "2 id"),
    (
        "fn id() -> u8 { 1 }\npub fn run() -> u32 { id(); { use std::process::*; id() } }",
        "2 id",
    ),
    (
        "mod words { pub use std::process::*; }\nuse words::*;\npub fn run() -> u32 { id() }",
        "3 id",
    ),
    (
        "use std::process::*;\npub mod inner { use super::*;\npub fn run() -> u32 { id() } }",
        "3 id",
    ),
    (
        "pub enum Kind { One }\nuse Kind::*;\nuse std::process::*;\n\
         pub fn run() -> Kind { drop(ExitCode::SUCCESS); One }",
        "4 ExitCode::SUCCESS",
    ),
];
const TAKEN_ELSEWHERE: [&str; 12] = [
    "fn id() -> u32 { 1 }\npub fn run() -> u32 { id() }",
    "pub struct ExitCode;\npub fn run() -> ExitCode { ExitCode }",
    "pub fn run() -> u32 { let id = 1; id }",
    "pub fn run(id: u32) -> u32 { id }",
    "pub fn run() -> u32 { fn id() -> u32 { 1 } id() }",
    "pub fn run() -> u32 { use crate::b::*; id() }",
    "pub fn run<ExitCode>(code: ExitCode) -> ExitCode { code }",
    "pub fn run() -> u32 { (|id| id)(1) }",
    "pub fn run() -> u32 { match Some(1) { Some(id) => id, None => 2 } }",
    "macro_rules! id { () => { 1 } }\npub fn run() -> u32 { id!() }",
    "pub trait Kind { type ExitCode; } impl Kind for u8 { type ExitCode = u8; }",
    "pub fn run() { 'id: loop { break 'id; } }",
];

fn banned_in_process(source: &str) -> Vec<(String, Option<usize>, String)> {
    let consumer = rust(source);
    consumer.target("pub fn id() -> u32 { 1 }\n");
    consumer.compiles("src/lib.rs", &[]);
    let entries = POLICY.trim_start_matches("      disallowed:\n");
    let function = entries.replace("std::fs", "std::process::id");
    let kind = entries.replace("std::fs", "std::process::ExitCode");
    let settings = format!("rust_roots: [src/lib.rs]\n      disallowed:\n{function}{kind}");
    consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
    consumer.located()
}

// DECISION: D105
#[test]
fn a_disallowed_name_that_a_wildcard_brings_is_found_where_it_is_used() {
    for (source, expected) in BEHIND_A_WILDCARD {
        let found = banned_in_process(&format!("{source}\n")).into_iter();
        let found = found.map(|(_, line, message)| {
            let message = message.replace(&format!("` {REASON}"), "");
            let name = message.replace("`std::process::", "");
            format!("{} {name}", line.unwrap_or_default())
        });
        assert_eq!(Vec::from_iter(found), [expected], "{source}");
    }
}

// DECISION: D105
#[test]
fn a_name_taken_elsewhere_beside_a_wildcard_is_no_disallowed_one() {
    for source in TAKEN_ELSEWHERE {
        let source = format!("use std::process::*;\n{source}\n");
        assert_eq!(banned_in_process(&source), [], "{source}");
    }
}
