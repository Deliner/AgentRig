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
fn a_python_module_named_as_a_rust_crate_is_disallowed_as_any_other() {
    for module in ["alloc", "core", "json", "std"] {
        let consumer = Consumer::new(Language::Python);
        consumer.source(&format!("import {module}\nfrom {module} import thing\n"));
        consumer.external(&format!("python: [{module}]"));
        let policy = POLICY.replace("std::fs", module);
        let roots = "rust_roots: []\n";
        consumer.configure(roots, &format!("{roots}{policy}"));
        let lines = consumer.located().into_iter().map(|(_, line, _)| line);
        assert_eq!(Vec::from_iter(lines), [Some(1), Some(2)], "{module}");
    }
}

// DECISION: D105
#[test]
fn an_allowed_name_is_not_taken_for_one_behind_a_farther_wildcard() {
    let consumer = rust(
        "use std::ptr::*;\npub fn run() -> bool { use std::fs::*; read(\"a\").is_ok() }\n\
         pub fn none() -> *const u8 { null() }\n",
    );
    consumer.compiles("src/lib.rs", &[]);
    let near = POLICY
        .replace("std::fs", "std::fs::read")
        .replace("src/b", "src/a");
    let far = POLICY.trim_start_matches("      disallowed:\n");
    let far = far.replace("std::fs", "std::ptr::read");
    let roots = "rust_roots: [src/lib.rs]\n";
    consumer.configure(roots, &format!("{roots}{near}{far}"));
    consumer.passes();
}

// DECISION: D105
#[test]
fn a_ban_speaks_though_another_one_allows_the_line_that_opens_the_name() {
    let source = "pub mod facade;\npub fn run() { let _ = facade::File::open(\"a\"); }\n";
    let consumer = rust(source);
    consumer.write("src/a/facade.rs", "pub use std::fs::File;\n");
    consumer.contract("src/a");
    consumer.compiles("src/lib.rs", &[]);
    let wide = POLICY.replace("src/b/**", "src/a/facade.rs");
    let narrow = POLICY.trim_start_matches("      disallowed:\n");
    let narrow = narrow.replace("path: std::fs", "path: std::fs::File::open");
    let roots = "rust_roots: [src/lib.rs]\n";
    consumer.configure(roots, &format!("{roots}{wide}{narrow}"));
    let message = format!("`std::fs::File::open` {REASON}");
    let expected = [("src/a/mod.rs".to_owned(), Some(2), message)];
    assert_eq!(consumer.located(), expected);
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
            "[std, log]",
            "pub fn run() { use log::log;\nlog!(log::Level::Info, \"yes\"); }\n",
            vec![(2, named("log::Level::Info"))],
        ),
        (
            "[std, log, tracing]",
            "use tracing::log;\nuse ::log::Record;\npub fn run(_: Record) { log!(log::Level::Info, \"yes\"); }\n",
            vec![(3, named("log::Level::Info"))],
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
            "dependency analysis incomplete: unresolved Rust name self::missing; imported, \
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
    ("#[cfg(test)]", "#[cfg(not(test))]", Some(7)),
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
fn a_disallowed_macro_is_found_where_an_import_names_it() {
    let source = "use alloc::vec;\npub fn run() -> usize { vec![1u8].len() }\n\
        pub mod inner { use super::*;\npub fn run() -> usize { vec![1u8].len() } }\n";
    for path in ["alloc::vec", "std::vec"] {
        let consumer = declared("[std, alloc]", source);
        let library = "extern crate alloc;\npub mod a;\npub mod b;\n";
        consumer.write("src/lib.rs", library);
        consumer.compiles("src/lib.rs", &[]);
        let banned = POLICY.replace("std::fs", path);
        let settings = format!("rust_roots: [src/lib.rs]\n{banned}");
        consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
        let message = format!("`{path}` {REASON}");
        let found = [("src/a/mod.rs".to_owned(), Some(1), message)];
        assert_eq!(consumer.located(), found, "{path}");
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
    let found = banned(&consumer, &["std::fs::write", "std::write"]);
    assert_eq!(found, ["1 std::fs::write", "3 std::write", "5 std::write"]);
}

// DECISION: D105
#[test]
fn a_type_that_shares_its_name_with_an_external_macro_is_no_disallowed_path() {
    let banned = POLICY.replace("std::fs", "std::matches::size");
    let settings = format!("rust_roots: [src/lib.rs]\n{banned}");
    for import in ["", "#[cfg(unix)]"] {
        let consumer = rust(&format!(
            "{import} pub use std::matches;\npub struct matches;\n\
             impl matches {{ fn size() -> u8 {{ 1 }} }}\n\
             pub fn run() -> u8 {{ matches::size() }}\n"
        ));
        consumer.configure("rust_roots: [src/lib.rs]\n", &settings);
        assert_eq!(consumer.located(), [], "{import}");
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

pub(super) fn banned(consumer: &Consumer, paths: &[&str]) -> Vec<String> {
    let entry = POLICY.trim_start_matches("      disallowed:\n");
    let entries = paths.iter().map(|path| entry.replace("std::fs", path));
    let entries = String::from_iter(entries);
    let settings = format!("disallowed:\n{entries}      rust_roots:");
    consumer.configure("rust_roots:", &settings);
    let found = consumer.located().into_iter().map(|(_, line, message)| {
        let message = message.replace(&format!("` {REASON}"), "");
        let name = message.replace('`', "");
        format!("{} {name}", line.unwrap_or_default())
    });
    Vec::from_iter(found)
}

// DECISION: D105
#[test]
fn a_disallowed_item_tells_which_of_two_wildcards_gives_its_module() {
    let own = "#[cfg(windows)] struct mpsc;\n\
               #[cfg(windows)] impl mpsc { fn channel<T>() {} }\n";
    for own in ["", own] {
        let source = format!(
            "use std::fs::*;\nuse std::sync::*;\npub fn run() {{\n{own}\
             drop(mpsc::channel::<u8>()) }}\n"
        );
        let consumer = rust(&source);
        consumer.compiles("src/a/mod.rs", &[]);
        let path = "std::sync::mpsc::channel";
        let line = 4 + own.lines().count();
        let expected = [format!("{line} {path}")];
        assert_eq!(banned(&consumer, &[path]), expected, "{source}");
    }
}

// DECISION: D105
#[test]
fn a_ban_speaks_at_a_call_through_a_line_that_names_what_a_wildcard_opens() {
    for (line, called) in [
        ("use crate::b::File;", "File"),
        ("pub use crate::b::File;", "File"),
        ("use crate::b::File as Held;", "Held"),
    ] {
        let source = format!("{line}\npub fn run() {{\ndrop({called}::open(\"a\")); }}\n");
        let consumer = rust(&source);
        consumer.target("pub use std::fs::*;\n");
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["std::fs::File::open"]);
        assert_eq!(found, ["3 std::fs::File::open"], "{line}");
    }
}

// DECISION: D105
#[test]
fn an_own_name_beside_a_wildcard_is_no_name_of_its_crate() {
    for (given, line) in [
        ("pub mod near { pub fn run() {} }", "use crate::b::near;"),
        (
            "pub mod near { pub fn run() {} }",
            "use crate::b::{near as far};",
        ),
        ("pub fn near() {}", "use crate::b::near;"),
        ("pub struct Near { pub size: u8 }", "use crate::b::Near;"),
    ] {
        let consumer = rust(&format!("{line}\n"));
        consumer.target(&format!("use std::fs::*;\n{given}\n"));
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["std::fs"]);
        assert!(found.is_empty(), "{given} {line}: {found:?}");
    }
}

const UNDER_CONDITIONS: [(&str, &str, &[&str]); 8] = [
    (
        "std::mem::swap",
        "use self::near as words;\npub mod near { pub fn swap() {} }\npub fn run() { #[cfg(not(unix))] use std::mem as words;\n#[cfg(unix)] use words::*;\n#[cfg(not(unix))] use self::near::*;\nswap() }\n",
        &[],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub mod near { #[cfg(not(unix))] pub struct MAX; #[cfg(unix)] pub const MAX: u8 = 1; }\n#[cfg(not(unix))] pub struct Held<T>(pub T);\n#[cfg(unix)] pub struct Held<const N: u8>;\npub fn run() { use self::near::*;\ndrop(std::mem::size_of::<Held<MAX>>()); }\n",
        &[],
    ),
    (
        "std::fs::read",
        "use self::near::*;\npub mod near { pub fn read(_: &str) {} }\npub mod low { pub fn read(_: &str) {} }\npub mod facade { #[cfg(not(unix))] pub use std::fs::*; #[cfg(unix)] pub use super::low::*; }\npub fn run() { #[cfg(unix)] use self::facade::*;\nread(\"a\"); }\n",
        &[],
    ),
    (
        "std::string::String::from",
        "#[cfg(not(unix))] pub struct String;\n#[cfg(unix)] pub fn run() {\ndrop(String::from(\"a\")); }\n",
        &["3 std::string::String::from"],
    ),
    (
        "std::string::String::from",
        "#[cfg(unix)] use std::fs::*;\npub mod low { pub struct String; impl String { pub fn from(_: &str) {} } }\npub fn run() {\n#[cfg(unix)] use self::low::String;\ndrop(String::from(\"a\")); }\n",
        &["5 std::string::String::from"],
    ),
    (
        "std::u8::MAX",
        "use std::u8::*;\npub mod near { #[cfg(unix)] pub const MAX: u8 = 1; }\npub struct Held<const N: u8>;\npub fn run() { use self::near::*;\ndrop(Held::<MAX>); }\n",
        &["5 std::u8::MAX"],
    ),
    (
        "std::collections::hash_map::RandomState::new",
        "pub mod near { pub mod hash_map { pub struct RandomState; impl RandomState { pub fn new() {} } } }\npub fn run() { #[cfg(not(unix))] use std::collections as words;\n#[cfg(unix)] use self::near as words;\nuse words::*;\ndrop(hash_map::RandomState::new()); }\n",
        &["5 std::collections::hash_map::RandomState::new"],
    ),
    (
        "std::fs::read",
        "pub mod far { pub mod tools { pub fn run() {} } }\npub mod low { pub mod tools { pub fn run() {} } }\npub mod facade { #[cfg(not(unix))] pub use super::far::tools; pub use super::low::*; }\nuse self::facade::*;\n#[cfg(unix)] pub fn run() {\ntools::run() }\n",
        &[],
    ),
];

// DECISION: D105
#[test]
fn a_name_is_judged_in_the_builds_of_its_line() {
    for (path, source, expected) in UNDER_CONDITIONS {
        let consumer = rust(source);
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(banned(&consumer, &[path]), expected, "{source}");
    }
}

// DECISION: D105
#[test]
fn a_facade_answers_for_a_ban_only_when_it_names_the_banned_path() {
    let module = "pub use std::process;\n";
    for (facade, source, expected) in [
        (
            "pub use std::process::id;\n",
            "pub fn run() -> u32 { crate::b::id() }\n",
            None,
        ),
        (
            module,
            "pub fn run() -> u32 { crate::b::process::id() }\n",
            Some("1 std::process::id"),
        ),
        (
            module,
            "use crate::b::process::id;\npub fn run() -> u32 { id() }\n",
            Some("1 std::process::id"),
        ),
        (
            module,
            "use crate::b::process;\npub fn run() -> u32 { process::id() }\n",
            Some("2 std::process::id"),
        ),
        (
            "mod low { pub use std::*; }\npub use self::low::process as part;\n",
            "pub fn run() -> u32 { crate::b::part::id() }\n",
            Some("1 std::process::id"),
        ),
    ] {
        let consumer = rust(source);
        consumer.target(facade);
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["std::process::id"]);
        assert_eq!(found, Vec::from_iter(expected), "{facade} {source}");
    }
}

// DECISION: D105
#[test]
fn a_crate_is_judged_in_the_builds_without_the_wildcards_that_bring_its_name() {
    let source = "pub mod first { pub use super::second::*; }\npub mod second { pub use tools::*; }\n#[cfg(not(unix))] use self::first::*;\npub fn run() {\nother::stop() }\n";
    let consumer = declared("[std, other, tools]", source);
    consumer.write("other.rs", "pub fn stop() {}\n");
    consumer.write("tools.rs", "pub mod other { pub fn stop() {} }\n");
    for name in ["other", "tools"] {
        consumer.compiles(&format!("{name}.rs"), &["--crate-name", name]);
    }
    consumer.compiles("src/lib.rs", &["--extern", "other", "--extern", "tools"]);
    let paths = ["other::stop", "tools::other::stop"];
    let found = paths.map(|path| format!("5 {path}"));
    assert_eq!(banned(&consumer, &paths), found);
}

// DECISION: D105
#[test]
fn a_name_is_judged_in_the_builds_of_its_file() {
    let consumer = rust("#[cfg(unix)] pub mod far;\n");
    let source =
        "use crate::b::*;\npub fn run() {\n#[cfg(not(unix))] use std::fs::*;\nread(\"a\") }\n";
    consumer.write("src/a/far.rs", source);
    consumer.contract("src/a");
    consumer.target("pub fn read(_: &str) {}\n");
    consumer.compiles("src/lib.rs", &[]);
    assert_eq!(banned(&consumer, &["std::fs::read"]), [""; 0]);
}

// DECISION: D105
#[test]
fn a_line_that_names_the_module_of_its_crates_name_gives_that_module() {
    let source = "use other::other;\npub fn run() {\nother::stop() }\n";
    let consumer = declared("[std, other]", source);
    consumer.write("other.rs", "pub mod other { pub fn stop() {} }\n");
    consumer.compiles("other.rs", &["--crate-name", "other"]);
    consumer.compiles("src/lib.rs", &["--extern", "other"]);
    let path = "other::other::stop";
    assert_eq!(banned(&consumer, &[path]), [format!("3 {path}")]);
}
