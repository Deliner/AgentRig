use super::{
    crates::peer,
    namesakes::{outgoing, outgoing_of, used_outside},
};
use crate::structural_lint::tests::architecture::{
    Consumer, INCOMPLETE, Language, declared, dependency_rules::measured, disallowed::banned,
    disallowed_crates::beside_two_crates, messages,
};
use serde_json::{Value, json};

#[test]
fn a_crate_is_told_from_a_module_or_a_function_of_its_name() {
    let library =
        "extern crate alloc;\npub mod app; pub mod facade; pub mod words;\npub fn alloc() {}\n";
    let facade = "pub use crate::words::core;\npub fn std() -> u8 { 1 }\n";
    let words = "pub mod core { pub mod level { pub fn own() -> u8 { 1 } } }\n";
    let directories = [("src/facade/mod.rs", facade), ("src/words/mod.rs", words)];
    let of_facade = |line: usize| format!("src/app/mod.rs:{line} uses src/facade/mod.rs");
    let of_words = |line: usize| format!("src/app/mod.rs:{line} uses src/words/mod.rs");
    for (app, used) in [
        (
            "pub fn run() -> usize { crate::alloc::vec::Vec::<u8>::new().len() }\n",
            json!({}),
        ),
        (
            "use crate::facade::*;\nuse std::cmp::max;\npub fn run() -> u8 { max(self::std(), 1) }\n",
            json!({ "src/facade": [of_facade(1), of_facade(3)] }),
        ),
        (
            "use crate::facade::*;\nuse std as noted;\npub fn run() -> u8 { noted() }\n",
            json!({ "src/facade": [of_facade(1), of_facade(2)] }),
        ),
        (
            "use core::level;\nuse crate::facade::core;\npub fn run() -> u8 { level::own() }\n",
            json!({ "src/words": [of_words(1), of_words(2), of_words(3)] }),
        ),
    ] {
        assert_eq!(outgoing_of(library, app, &directories), used, "{app}");
    }
}

#[test]
fn a_crate_is_known_by_the_name_its_root_gives_it() {
    let library = "extern crate self as own;\npub mod app;\npub mod parser;\n";
    let parser = [("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n")];
    for app in [
        "pub fn run() -> u8 { own::parser::run() }\n",
        "pub fn run() -> u8 { ::own::parser::run() }\n",
        "pub fn run() -> u8 { crate::own::parser::run() }\n",
        "pub use own::parser::run;\n",
        "pub fn run() -> u8 { assert!(own::parser::run() > 0); 1 }\n",
    ] {
        let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
        assert_eq!(outgoing_of(library, app, &parser), used, "{app}");
    }
    let used = json!({"src/parser": ["src/app/mod.rs:2 uses src/parser/mod.rs"]});
    let library = "pub mod app;\npub mod parser;\n";
    for app in [
        "extern crate self as own;\npub fn run() -> u8 { own::parser::run() }\n",
        "pub fn run() -> u8 { extern crate self as own;\nown::parser::run() }\n",
    ] {
        assert_eq!(outgoing_of(library, app, &parser), used, "{app}");
    }
}

#[test]
fn a_line_that_names_a_crate_gives_its_module_the_name() {
    let value = "string::String::new().len()";
    let parser = [("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n")];
    for (named, path) in [
        ("extern crate alloc;", "crate::alloc"),
        ("extern crate alloc as heap;", "crate::heap"),
        ("extern crate alloc as heap;", "heap"),
        ("extern crate alloc as heap;", "::heap"),
        ("pub extern crate std as heap;", "crate::heap"),
        (
            "#[cfg(unix)] extern crate alloc as heap; #[cfg(windows)] extern crate std as heap;",
            "crate::heap",
        ),
    ] {
        let library = format!("{named}\npub mod app;\npub mod parser;\n");
        let app = format!("pub fn run() -> usize {{ {path}::{value} }}\n");
        assert_eq!(outgoing_of(&library, &app, &parser), json!({}), "{named}");
    }
}

#[test]
fn a_crate_of_the_language_is_linked_where_the_program_leaves_it_out() {
    let parser = [("src/parser/mod.rs", "pub fn run() -> u8 { 1 }\n")];
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    for (named, inside) in [
        ("extern crate std as _;", ""),
        ("extern crate std as own;", "pub use crate::own::mem::take;"),
        ("", "extern crate std; pub use self::std::mem::take;"),
    ] {
        let library = format!("#![no_std]\n{named}\npub mod app;\npub mod parser;\n");
        let app = format!("pub fn run() -> u8 {{ crate::parser::run() }}\n{inside}\n");
        assert_eq!(
            outgoing_of(&library, &app, &parser),
            used,
            "{named}{inside}"
        );
    }
}

#[test]
fn a_crate_and_a_module_of_one_name_behind_two_wildcards_are_disputed() {
    let parser = "mod words { use super::reader::*; pub use super::lexer::*; }\n\
        mod reader { pub extern crate std as token; }\nmod lexer;\n\
        pub mod facade { pub use super::words::*; pub use super::third::*; }\n\
        mod third { pub extern crate core as token; }\n";
    let lexer = "pub mod token { pub mod mem { pub fn size_of<T>() -> usize { 2 } } }\n";
    let directory = [
        ("src/parser/mod.rs", parser),
        ("src/parser/lexer.rs", lexer),
    ];
    let app = "pub fn run() -> usize { crate::parser::facade::token::mem::size_of::<u8>() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    assert_eq!(outgoing(app, &directory), used);
}

#[test]
fn a_crate_outside_the_configured_ones_stays_unknown_under_another_name() {
    let source = "extern crate other as heap;\npub fn run() -> u8 { heap::mem::take(&mut 1) }\n";
    declared("[std]", source).rejects("unresolved Rust name heap::mem::take");
}

#[test]
fn a_crate_name_is_told_from_one_that_begins_like_it() {
    let source = "\npub fn run(value: [u8; 2]) { own_affinity::mem::forget(value) }\n";
    let consumer = declared("[std, core]", source);
    let library = "extern crate core as own;\n#[cfg(unix)] extern crate std as own_affinity;\n\
        #[cfg(not(unix))] extern crate core as own_affinity;\npub mod a;\npub mod b;\n";
    consumer.write("src/lib.rs", library);
    consumer.compiles("src/lib.rs", &[]);
    let banned = banned(
        &consumer,
        &["core_affinity::mem::forget", "std::mem::forget"],
    );
    assert_eq!(banned, ["2 std::mem::forget"]);
}

const TOOLS: &str = "pub mod tools { pub fn run() -> u8 { 1 } }\n";
const NAMED_BESIDE: [&str; 5] = [
    "pub use crate::parser::tools;\npub fn one() -> u8 { extern crate alloc as tools; 1 }\n",
    "pub use self::part::*;\npub use crate::parser::*;\nmod part;\n",
    "#[cfg(windows)] extern crate alloc as tools;\npub use crate::parser::*;\n",
    "#[cfg(windows)] extern crate alloc as tools;\n\
     #[cfg(not(windows))] pub use crate::parser::tools;\n",
    "#[cfg(windows)] include!(\"part.rs\");\npub use crate::parser::*;\n",
];

#[test]
fn a_crate_name_that_is_closed_or_absent_hides_no_open_module() {
    let library = "pub mod app;\npub mod facade;\npub mod parser;\n";
    let app = "pub fn run() -> u8 { crate::facade::tools::run() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    for facade in NAMED_BESIDE {
        let directories = [
            ("src/parser/mod.rs", TOOLS),
            ("src/facade/mod.rs", facade),
            ("src/facade/part.rs", "extern crate alloc as tools;\n"),
        ];
        assert_eq!(outgoing_of(library, app, &directories), used, "{facade}");
    }
}

#[test]
fn a_function_of_a_local_crate_hides_no_module_of_its_name() {
    let consumer = peer(
        "use peer::one;\nuse self::near::*;\nmod near { pub mod one { pub fn run() {} } }\npub fn run() { one::run() }\n",
    );
    consumer.target("pub fn one() {}\n");
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer"]);
    consumer.passes();
}

#[test]
fn a_module_behind_a_wildcard_is_no_crate_of_its_name() {
    let library = "extern crate alloc as tools;\npub mod app;\npub mod parser;\n";
    let app = "use crate::parser::*;\npub fn run() -> u8 { tools::run() }\n";
    let used = [1, 2].map(|line| format!("src/app/mod.rs:{line} uses src/parser/mod.rs"));
    let found = outgoing_of(library, app, &[("src/parser/mod.rs", TOOLS)]);
    assert_eq!(found, json!({ "src/parser": used }));
}

#[test]
fn a_line_of_a_block_over_another_name_of_a_crate_is_entered_in_macro_text() {
    let consumer = peer(
        "macro_rules! call { ($one:expr) => { $one } }\npub fn run() -> u8 {\n\
         use peer as words;\nuse words::parse;\ncall!(parse::load()) }\n",
    );
    consumer.target("pub mod parse;\npub fn parse() -> u8 { 1 }\n");
    consumer.write("src/b/parse.rs", "pub fn load() -> u8 { 1 }\n");
    consumer.contract("src/b");
    let used = json!({"src/b": [
        "src/a/mod.rs:3 uses src/b/mod.rs",
        "src/a/mod.rs:4 uses src/b/parse.rs",
        "src/a/mod.rs:5 uses src/b/parse.rs",
    ]});
    assert_eq!(used_outside(&consumer, "src/a"), used);
}

struct CalledBare {
    root: &'static str,
    external: &'static str,
    app: &'static str,
}

const BROUGHT_BY_THE_ROOT: [CalledBare; 3] = [
    CalledBare {
        root: "#[macro_use] extern crate custom;",
        external: "[std, custom]",
        app: "pub fn run() { made!(1); }",
    },
    CalledBare {
        root: "#[macro_use(made)] extern crate custom;",
        external: "[std, custom]",
        app: "pub fn run() { made!(1); }",
    },
    CalledBare {
        root: "#[macro_use] extern crate serde;",
        external: "[std, serde]",
        app: "#[derive(Serialize)] pub struct Value;",
    },
];
const NOT_BROUGHT_BY_THE_ROOT: [CalledBare; 4] = [
    CalledBare {
        root: "extern crate custom;",
        external: "[std, custom]",
        app: "pub fn run() { made!(1); }",
    },
    CalledBare {
        root: "#[macro_use(other)] extern crate custom;",
        external: "[std, custom]",
        app: "pub fn run() { made!(1); }",
    },
    CalledBare {
        root: "#[macro_use] extern crate std;",
        external: "[std]",
        app: "pub fn run() { made!(1); }",
    },
    CalledBare {
        root: "#[macro_use] extern crate custom;",
        external: "[std, custom]",
        app: "pub fn run() { self::made!(1); }",
    },
];

#[test]
fn a_crate_under_macro_use_brings_the_macros_that_nothing_nearer_brings() {
    let project = |called: &CalledBare| {
        let CalledBare {
            root,
            external,
            app,
        } = called;
        let root = format!("{root}\npub mod app;\n");
        let files = [("src/lib.rs", root.as_str()), ("src/app/mod.rs", app)];
        let consumer = measured(Language::Rust, "file-cycle", &files);
        consumer.external(&format!("rust: {external}"));
        consumer
    };
    for called in &BROUGHT_BY_THE_ROOT {
        project(called).passes();
    }
    for called in &NOT_BROUGHT_BY_THE_ROOT {
        project(called).fails("made; imported");
    }
}

#[test]
fn a_macro_behind_a_wildcard_hides_no_crate_of_its_name() {
    let source = "use custom::prelude::*;\ncustom! { one }\npub fn run() { custom::part::run() }\n";
    let consumer = declared("[std, custom]", source);
    let found = banned(&consumer, &["custom::part"]);
    assert_eq!(found, ["3 custom::part::run"]);
}

#[test]
fn a_crate_that_is_named_only_after_as_is_told_from_a_new_name_there() {
    let library = "pub type Size = u32;\npub trait Go { fn go() -> u8; }\n\
                   impl Go for u8 { fn go() -> u8 { 1 } }\npub fn size() -> u8 { 1 }\n";
    for (source, expected) in [
        (
            "pub fn run(a: u8) -> u32 { a as peer::Size }\n",
            &["1 peer::Size"][..],
        ),
        (
            "pub fn run() -> u8 { <u8 as peer::Go>::go() }\n",
            &["1 peer::Go::go"],
        ),
        (
            "mod own { pub fn size() -> u8 { 1 } }\nuse own as peer;\npub fn run() -> u8 { peer::size() }\n",
            &[],
        ),
    ] {
        let consumer = peer(source);
        consumer.target(library);
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        let found = banned(&consumer, &["peer::Size", "peer::Go", "peer::size"]);
        assert_eq!(found, expected, "{source}");
    }
}

#[test]
fn a_crate_that_only_the_macro_of_another_crate_names_is_known_at_the_call() {
    for path in ["::low::go()", "low::go()", "{ use low::deep; deep::go() }"] {
        let tell = format!("#[macro_export] macro_rules! tell {{ () => {{ {path} }} }}\n");
        let low = "pub mod deep { pub fn go() -> u8 { 1 } }\npub fn go() -> u8 { 1 }\n";
        let caller = "pub fn run() -> u8 { peer::tell!() }\n";
        let consumer = beside_two_crates("pub fn run() -> u8 { 1 }\n", &tell, caller);
        consumer.write("src/low/mod.rs", low);
        consumer.contract("src");
        consumer.contract("src/low");
        consumer.configure("src/far/mod.rs]", "src/far/mod.rs, src/low/mod.rs]");
        consumer.configure(
            "        far: ",
            "        low: src/low/mod.rs\n        far: ",
        );
        consumer.external("rust: [std]");
        for (file, name, needs) in [
            ("src/low/mod.rs", "low", &[][..]),
            ("src/b/mod.rs", "peer", &["--extern", "low"]),
            (
                "src/far/mod.rs",
                "far",
                &["--extern", "low", "--extern", "peer"],
            ),
        ] {
            consumer.compiles(file, &[&["--crate-name", name], needs].concat());
        }
        consumer.passes();
        let used = json!({"src/low": ["src/b/mod.rs:1 uses src/low/mod.rs"]});
        assert_eq!(used_outside(&consumer, "src/b"), used, "{path}");
    }
}

#[test]
fn a_path_from_the_crate_in_a_macro_counts_alike_whoever_calls_it() {
    let library = "extern crate self as own;\npub mod low;\npub mod part;\npub mod app;\n";
    let low = ("src/low/mod.rs", "pub fn go() -> u8 { 1 }\n");
    let used = json!({"src/part": ["src/app/mod.rs:1 uses src/part/mod.rs"]});
    let within = ["pub(crate) use tell;\n", "", "crate::app::tell!()"];
    let exported = ["", "#[macro_export] ", "crate::tell!()"];
    for (body, [offer, mark, call]) in [
        ("crate::part::go()", within),
        ("::own::part::go()", within),
        ("$crate::part::go()", exported),
        ("own::part::go()", within),
        ("{ use crate::part; part::go() }", within),
        ("{ use $crate::part as p; p::go() }", exported),
        ("{ use own::part::{self}; part::go() }", within),
    ] {
        let app = format!("{mark}macro_rules! tell {{ () => {{ {body} }} }}\n{offer}");
        let part = format!("pub(crate) use crate::low::go;\npub fn run() -> u8 {{ {call} }}\n");
        let files = [
            ("src/lib.rs", library),
            low,
            ("src/part/mod.rs", &part),
            ("src/app/mod.rs", &app),
        ];
        let consumer = measured(Language::Rust, "file-cycle", &files);
        consumer.compiles("src/lib.rs", &[]);
        assert_eq!(used_outside(&consumer, "src/app"), used, "{app}");
    }
}

struct Lowest {
    text: &'static str,
    tests: &'static str,
}

const ALSO_IN_THE_MIDDLE: [&str; 4] = [
    "",
    "#[cfg(test)] mod checks { pub fn run() -> u8 { TOP::go() } }",
    "pub fn own(TOP: u8) -> u8 { TOP }",
    "pub mod TOP { pub fn own() -> u8 { 1 } } pub fn near() -> u8 { TOP::own() }",
];
const NAMING_THE_TOP: [Lowest; 5] = [
    Lowest {
        text: "#[cfg(test)] mod checks { pub fn run() -> u8 { TOP::go() } }",
        tests: "",
    },
    Lowest {
        text: "#[cfg(all(test, unix))] mod checks;",
        tests: "pub fn run() -> u8 { TOP::go() }\n",
    },
    Lowest {
        text: "#[cfg(test)] #[path = \"checks.rs\"] mod tested;",
        tests: "pub fn run() -> u8 { TOP::go() }\n",
    },
    Lowest {
        text: "pub fn own(TOP: u8) -> u8 { TOP }",
        tests: "",
    },
    Lowest {
        text: "pub mod TOP { pub fn own() -> u8 { 1 } } pub fn near() -> u8 { TOP::own() }",
        tests: "",
    },
];
const ORDERS: [[&str; 3]; 6] = [
    ["one", "six", "two"],
    ["one", "two", "six"],
    ["six", "one", "two"],
    ["six", "two", "one"],
    ["two", "one", "six"],
    ["two", "six", "one"],
];

fn file(name: &str) -> String {
    format!("src/{name}/mod.rs")
}

fn called(folder: &str) -> &str {
    folder.rsplit('/').next().unwrap()
}

fn three_crates(lowest: &Lowest, beside: &str, folders: [&str; 3]) -> Consumer {
    let names = folders.map(called);
    let [low, middle, top] = names;
    let named = |text: &str| text.replace("TOP", top);
    let low_text = named(lowest.text) + "\npub fn go() -> u8 { 1 }\n";
    let middle_text = format!("pub use {low}::go;\n{}\n", named(beside));
    let top_text = format!("pub use {middle}::go;\npub fn own() -> u8 {{ {low}::go() }}\n");
    let consumer = measured(Language::Rust, "file-cycle", &[("src/lib.rs", "")]);
    for (folder, text) in folders.iter().zip([low_text, middle_text, top_text]) {
        consumer.write(&file(folder), &text);
        consumer.contract(&format!("src/{folder}"));
    }
    let checks = format!("src/{}/checks.rs", folders[0]);
    consumer.write(&checks, &named(lowest.tests));
    consumer.contract("src");
    let roots = folders.map(file).join(", ");
    let crates = folders.map(|folder| format!("\n        {}: {}", called(folder), file(folder)));
    let crates = crates.concat();
    let roots = format!("rust_roots: [src/lib.rs, {roots}]\n      rust_crates:{crates}");
    consumer.configure("rust_roots: [src/lib.rs]", &roots);
    compile_with_tests(&consumer, folders);
    consumer
}

fn compile_with_tests(consumer: &Consumer, folders: [&str; 3]) {
    let [low, middle, top] = folders.map(called);
    let needs = [
        &[][..],
        &["--extern", low],
        &["--extern", low, "--extern", middle],
    ];
    for (folder, needs) in folders.iter().zip(needs) {
        let named = ["--crate-name", called(folder)];
        consumer.compiles(&file(folder), &[&named, needs].concat());
    }
    let tested = ["--test", "--crate-name", "tested", "--extern", top];
    consumer.compiles(&file(folders[0]), &tested);
}

fn is_read_whole(consumer: &Consumer) {
    let told = messages(&consumer.lint()).concat();
    assert!(!told.contains(INCOMPLETE), "{told}");
}

fn uses_the_lower_crates(consumer: &Consumer, [low, middle, top]: [&str; 3]) {
    is_read_whole(consumer);
    let folder = |name: &str| format!("src/{name}");
    for (user, uses) in [(top, &[(1, middle), (2, low)][..]), (middle, &[(1, low)])] {
        let uses = uses.iter().map(|(line, used)| {
            let edge = format!("{}:{line} uses {}", file(user), file(used));
            (folder(used), json!([edge]))
        });
        let expected = Value::Object(uses.collect());
        assert_eq!(used_outside(consumer, &folder(user)), expected);
    }
}

#[test]
fn a_circle_of_three_crates_opens_at_the_tests_whatever_the_crates_are_called() {
    for lowest in &NAMING_THE_TOP {
        for beside in ALSO_IN_THE_MIDDLE {
            for names in ORDERS {
                uses_the_lower_crates(&three_crates(lowest, beside, names), names);
            }
        }
    }
}

#[test]
fn crates_kept_among_tests_are_read_whole_in_a_circle_whatever_they_are_called() {
    let [named_in_a_test, ..] = &NAMING_THE_TOP;
    for [low, middle, top] in ORDERS {
        let [middle, among_tests] = [middle, top].map(|name| format!("tests/{name}"));
        for top in [&among_tests, top] {
            is_read_whole(&three_crates(named_in_a_test, "", [low, &middle, top]));
        }
    }
}

#[test]
fn working_code_kept_in_a_folder_of_tests_is_read_in_a_circle_whatever_the_crates_are_called() {
    let [named_in_a_test, ..] = &NAMING_THE_TOP;
    for names in ORDERS {
        let [low, middle, top] = names;
        let consumer = three_crates(named_in_a_test, "", names);
        for (user, used) in [(middle, low), (top, middle)] {
            consumer.write(&file(user), "pub mod tests;\npub use tests::go;\n");
            let part = format!("src/{user}/tests/mod.rs");
            consumer.write(&part, &format!("pub use {used}::go;\n"));
        }
        compile_with_tests(&consumer, names);
        is_read_whole(&consumer);
    }
}
