use super::project::{compiled, written};
use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::disallowed_crates::{
    beside_two_crates, compile_with_two_crates,
};
use std::iter::once;

const ID: &str = "std::process::id";
const HUB: (&str, &str) = (
    "src/hub/mod.rs",
    "pub fn one() -> u32 { std::process::id() }\n",
);
const NOTED: &str = "macro_rules! note { () => {
#[cfg(feature = \"slow\")] pub fn slow() -> u32 { std::process::id() } } }
";
const MACHINES: [&str; 9] = [
    "aarch64",
    "arm",
    "loongarch64",
    "powerpc64",
    "riscv32",
    "riscv64",
    "s390x",
    "x86",
    "x86_64",
];

fn under(condition: &str, text: &str) -> String {
    format!("#[cfg({condition})]\n{text}")
}

#[test]
fn a_macro_called_before_the_file_that_defines_it_keeps_its_condition() {
    let twice = under("feature = \"log\"", NOTED) + &under("not(feature = \"log\")", NOTED);
    let files = [
        ("src/lib.rs", "#[macro_use] mod macros;\nnote!();\n"),
        ("src/macros/mod.rs", &twice),
    ];
    let expected = ["3 std::process::id", "6 std::process::id"];
    assert_eq!(banned(&compiled(&files), &[ID]), expected);
}

#[test]
fn a_condition_at_the_call_is_met_with_each_condition_of_a_later_macro() {
    let put = "#[macro_export] macro_rules! put { ($($one:item)*) => { $($one)* } }\n";
    let deep =
        "#[macro_export] macro_rules! put { ($($one:item)*) => { pub mod sub { $($one)* } } }\n";
    let macros = under("feature = \"x\"", put) + &under("not(feature = \"x\")", deep);
    let user = "pub mod tool;\n\
                crate::put! { #[cfg(feature = \"y\")] pub fn go(a: &mut u8, b: &mut u8) {\n\
                super::tool::place::swap(a, b) } }\n";
    let files = [
        ("src/lib.rs", "pub mod tool;\npub mod user;\nmod macros;\n"),
        ("src/tool/mod.rs", "pub use std::mem as place;\n"),
        ("src/user/mod.rs", user),
        ("src/user/tool/mod.rs", "pub use std::ptr as place;\n"),
        ("src/macros/mod.rs", &macros),
    ];
    let found = banned(&compiled(&files), &["std::mem::swap", "std::ptr::swap"]);
    assert_eq!(found, ["3 std::mem::swap", "3 std::ptr::swap"]);
}

const PASSING: &str = "macro_rules! put { ($($one:tt)*) => { $($one)* } }\n";
const DROPPING: &str = "macro_rules! put { ($($one:tt)*) => {} }\n";
const STARTED: &str = "pub fn run() -> u32 { std::process::id() }";

#[test]
fn a_call_is_read_with_each_definition_it_may_take() {
    let [on, off] = ["feature = \"std\"", "not(feature = \"std\")"];
    let inner = format!("put! {{ #[cfg({off})] {STARTED} }}\n");
    let plain = format!("put! {{ {STARTED} }}\n");
    let both = under(on, PASSING) + &under(off, PASSING);
    let second = under(on, DROPPING) + &under(off, PASSING);
    let first = under(on, PASSING) + &under(off, DROPPING);
    let apart = format!("pub mod one {{ {PASSING}put! {{ pub fn far() {{}} }} }}\n");
    let apart = under(off, &apart) + PASSING;
    let deep = format!("pub mod deep {{\n{inner}}}\n");
    for (macros, outer, call) in [
        (&both, "feature = \"alloc\"", &inner),
        (&both, "feature = \"alloc\"", &deep),
        (&apart, "windows", &deep),
        (&second, "windows", &plain),
        (&first, "windows", &plain),
        (
            &(PASSING.to_owned() + &under(on, DROPPING)),
            "windows",
            &plain,
        ),
    ] {
        let source = macros.clone() + &under(outer, call);
        let line = source.lines().position(|line| line.contains("process"));
        let expected = format!("{} {ID}", line.unwrap() + 1);
        let found = banned(&compiled(&[("src/lib.rs", &source)]), &[ID]);
        assert_eq!(found, [expected], "{source}");
    }
}

#[test]
fn every_line_is_read_before_a_second_way_to_it() {
    let paths = MACHINES.map(|machine| format!("src/switch/{machine}/mod.rs"));
    let machines = MACHINES.map(|machine| {
        let line = format!("pub mod {machine};\n");
        under(&format!("target_arch = \"{machine}\""), &line)
    });
    let machines = String::from_iter(machines);
    let line = "pub mod switch;\n";
    let library = under("feature = \"std\"", line) + &under("not(feature = \"std\")", line);
    let library = format!("pub mod hub;\n{library}");
    let machine = "pub fn go() -> u32 { crate::hub::one() }\n";
    let own = [
        ("src/lib.rs", library.as_str()),
        ("src/switch/mod.rs", &machines),
        HUB,
    ];
    let machines = paths.iter().map(|path| (path.as_str(), machine));
    compiled(&Vec::from_iter(own.into_iter().chain(machines))).passes();
}

const OWN_SELECT: &str = "#[macro_export] macro_rules! cfg_select {
    ({ $($text:tt)* }) => {{ $crate::cfg_select! { $($text)* } }};
    (_ => { $($text:tt)* }) => { $($text)* };
    ($on:meta => $text:tt $($rest:tt)+) => {
        #[cfg($on)] $crate::cfg_select! { _ => $text }
        #[cfg(not($on))] $crate::cfg_select! { $($rest)+ }
    }
}
";

#[test]
fn a_macro_of_the_language_stands_where_the_own_one_of_its_name_is_switched_off() {
    let own = under("not(feature = \"nightly\")", OWN_SELECT);
    let library = "#[macro_use] mod macros;\npub mod part;\n";
    let conditional = under("not(feature = \"nightly\")", library);
    let part = "cfg_select! {\nunix => { pub fn go() -> u32 { std::process::id() } }\n\
                windows => { pub fn go() -> u32 { std::process::id() } }\n\
                _ => { pub fn go() -> u32 { std::process::id() } } }\n";
    let expected = [2, 3, 4].map(|line| format!("{line} std::process::id"));
    for (library, own) in [(library, own.as_str()), (&conditional, OWN_SELECT)] {
        let files = [
            ("src/lib.rs", library),
            ("src/macros/mod.rs", own),
            ("src/part/mod.rs", part),
        ];
        assert_eq!(banned(&compiled(&files), &[ID]), expected);
    }
}

#[test]
fn an_unconditional_macro_stands_where_the_conditional_one_of_its_name_is_switched_off() {
    let plain = NOTED.replace("slow", "calm");
    let library = plain.clone() + &under("feature = \"log\"", NOTED) + "note!();\n";
    let found = banned(&compiled(&[("src/lib.rs", &library)]), &[ID]);
    assert_eq!(found, ["2 std::process::id", "5 std::process::id"]);
    let module = under("feature = \"log\"", "#[macro_use] mod macros;\n");
    let library = plain + &module + "note!();\n";
    let files = [
        ("src/lib.rs", library.as_str()),
        ("src/macros/mod.rs", NOTED),
    ];
    let found = banned(&compiled(&files), &[ID]);
    assert_eq!(found, ["2 std::process::id", "2 std::process::id"]);
}

#[test]
fn a_line_is_read_with_the_macro_that_its_build_defines() {
    let passes = "macro_rules! put { ($($one:item)*) => { $($one)* } }\n";
    let drops = "macro_rules! put { ($($one:item)*) => {} }\n";
    let on = "feature = \"new\"";
    let off = "not(feature = \"new\")";
    for (plain, conditional, line) in [(passes, drops, on), (drops, passes, off)] {
        let line = under(line, "pub fn go() {}\n");
        let calling = format!("put! {{\n{line}}}\n");
        let macros = plain.to_owned() + &under(on, conditional);
        let whole = macros.clone() + &calling;
        compiled(&[("src/lib.rs", &whole)]).passes();
        let library = format!("#[macro_use] mod macros;\nmod part;\n{calling}");
        let files = [
            ("src/lib.rs", library.as_str()),
            ("src/macros/mod.rs", &macros),
            ("src/part/mod.rs", "pub fn go() {}\n"),
        ];
        compiled(&files).passes();
    }
}

#[test]
fn a_call_that_no_build_reads_is_told_though_another_call_of_the_macro_is_read() {
    let without =
        "macro_rules! without { ($one:item) => { #[cfg(not(feature = \"net\"))] $one } }\n";
    let modules = MACHINES.map(|machine| {
        let line = format!("pub mod {machine};\n");
        under(&format!("target_arch = \"{machine}\""), &line)
    });
    let library = without.to_owned() + &String::from_iter(modules);
    let paths = MACHINES.map(|machine| format!("src/{machine}/mod.rs"));
    let own = ("src/lib.rs", library.as_str());
    let machine = "without! {\npub fn go() -> u32 { std::process::id() } }\n";
    let machines = paths.iter().map(|path| (path.as_str(), machine));
    let files = Vec::from_iter(once(own).chain(machines));
    let found = banned(&compiled(&files), &[ID]);
    let unread = "1 dependency analysis incomplete: Rust conditional expansion is not analyzed";
    assert!(found.iter().any(|line| line == unread), "{found:?}");
}

#[test]
fn a_file_declared_in_an_unread_macro_is_told_at_its_line() {
    let unread = "dependency analysis incomplete: \
                  file of a Rust module declared in an unread macro is not analyzed";
    let library = "fore::cfg_if! { if #[cfg(unix)] {\npub mod part; } else { pub fn go() {} } }\n";
    let part = ("src/part/mod.rs", "pub fn run() {}\n");
    let consumer = written(&[("src/lib.rs", library), part]);
    consumer.external("rust: [std, fore]");
    let expected = ("src/lib.rs".to_owned(), Some(2), unread.to_owned());
    assert_eq!(consumer.located(), [expected]);
}

#[test]
fn a_module_named_in_the_text_of_an_expression_declares_no_file() {
    compiled(&[("src/lib.rs", "pub fn run() { fore::json!(mod part;); }\n")]).passes();
}

#[test]
fn a_file_of_a_macro_that_runs_deep_is_told_only_when_no_build_reads_it() {
    let steps = "macro_rules! each { () => {}; ({ $($one:tt)* } $($rest:tt)*) => { $($one)* each! { $($rest)* } }; }\n";
    let items = (0..40).map(|number| format!("{{ pub fn f{number}() {{}} }}\n"));
    let items = String::from_iter(
        once(steps.to_owned())
            .chain(once("each! {\n".to_owned()))
            .chain(items),
    );
    let library = format!("{items}{{ pub mod part; }}\n}}\n");
    let part = ("src/part/mod.rs", "pub fn run() {}\n");
    compiled(&[("src/lib.rs", &library), part]).passes();
}

#[test]
fn a_condition_stated_again_inside_a_macro_is_read_where_its_file_is_two_modules() {
    let line = "mod low;\n";
    let library = under("feature = \"open\"", line) + &under("not(feature = \"open\")", line);
    let low = "macro_rules! make { () => { #[cfg(feature = \"deep\")] pub fn made() {} } }\n\
               #[cfg(feature = \"deep\")]\npub mod inner { make!(); }\n";
    compiled(&[("src/lib.rs", &library), ("src/low/mod.rs", low)]).passes();
}

#[test]
fn a_macro_called_from_two_files_is_read_under_its_condition_in_both() {
    let macros = "macro_rules! put { () => { 0u32 } }\n#[cfg(feature = \"a\")]\n\
                  macro_rules! put { () => {{ #[cfg(not(feature = \"b\"))]\nstd::process::id(); 1u32 }} }\n";
    let library = "#[macro_use] mod macros;\npub mod part;\n\
                   #[cfg(feature = \"c\")] pub fn one() -> u32 { put!() }\n";
    let part = "#[cfg(not(feature = \"c\"))] pub fn two() -> u32 { put!() }\n\
                pub fn three() -> u32 { put!() }\n";
    let files = [
        ("src/lib.rs", library),
        ("src/macros/mod.rs", macros),
        ("src/part/mod.rs", part),
    ];
    assert_eq!(banned(&compiled(&files), &[ID]), [format!("4 {ID}")]);
}

#[test]
fn a_macro_of_another_crate_is_read_under_the_condition_it_stands_under_there() {
    let source = "#[cfg(feature = \"far\")] far::put!();\n";
    for far in [
        "#[cfg(feature = \"a\")] #[macro_export] macro_rules! put { () => {\n\
         #[cfg(not(feature = \"b\"))] pub fn go() -> u32 { std::process::id() } } }\n",
        "#[cfg(feature = \"a\")] mod inner { #[macro_export] macro_rules! put { () => {\n\
         #[cfg(not(feature = \"b\"))] pub fn go() -> u32 { std::process::id() } } } }\n",
    ] {
        let consumer = beside_two_crates(source, "", far);
        consumer.external("rust: [std]");
        compile_with_two_crates(&consumer);
        assert_eq!(banned(&consumer, &[ID]), [format!("2 {ID}")], "{far}");
    }
}

#[test]
fn a_macro_made_by_a_macro_of_a_third_crate_is_read_under_the_condition_of_that_one() {
    let far = "#[cfg(feature = \"a\")] #[macro_export] macro_rules! make { () => {\n\
               #[macro_export] macro_rules! put { () => {\n\
               #[cfg(not(feature = \"b\"))] pub fn go() -> u32 { std::process::id() } } } } }\n";
    let peer = "#[cfg(feature = \"far\")] far::make!();\n";
    let source = "#[cfg(feature = \"peer\")] peer::put!();\n";
    let consumer = beside_two_crates(source, peer, far);
    consumer.external("rust: [std]");
    compile_with_two_crates(&consumer);
    assert_eq!(banned(&consumer, &[ID]), [format!("3 {ID}")]);
}

#[test]
fn a_macro_made_twice_by_one_line_is_read_under_the_condition_of_the_one_that_is_called() {
    let near = "pub mod near { pub use std::process::id; }\n";
    let make = |inner: &str| {
        format!(
            "macro_rules! make {{ ($name:ident) => {{ #[macro_export] macro_rules! $name {{ () => {{\n\
             #[cfg({inner})] pub fn go() -> u32 {{ crate::a::near::id() }} }} }} }} }}\n"
        )
    };
    let (on, off) = ("feature = \"a\"", "not(feature = \"a\")");
    for (inner, made, called) in [
        (
            "not(feature = \"b\")",
            under(on, "make!(one);\n") + &under(off, "make!(two);\n"),
            under(on, "far::one!();\n"),
        ),
        (
            "all(feature = \"b\", not(feature = \"c\"))",
            under(on, "make!(one);\n") + &under(off, "make!(two);\n"),
            under(on, "far::one!();\n"),
        ),
        (
            "all(feature = \"b\", not(feature = \"c\"))",
            under(off, "make!(one);\n") + &under(on, "make!(two);\n"),
            under(off, "far::one!();\n"),
        ),
        (
            "feature = \"b\"",
            "make!(one);\n".to_owned() + &under(on, "make!(two);\n"),
            under(off, "far::one!();\n"),
        ),
    ] {
        let consumer = beside_two_crates(&(near.to_owned() + &called), "", &(make(inner) + &made));
        consumer.external("rust: [std]");
        compile_with_two_crates(&consumer);
        let cycle = "2 directory dependency cycle: src/a -> src/far -> src/a; \
                     src/a/mod.rs:3 uses src/far/mod.rs; src/far/mod.rs:2 uses src/a/mod.rs";
        let expected = [format!("1 {ID}"), cycle.to_owned()];
        assert_eq!(banned(&consumer, &[ID]), expected, "{made}{called}");
    }
}

#[test]
fn a_macro_that_defines_its_own_name_again_is_read_to_the_end() {
    let again = "() => {{ macro_rules! put { () => { std::process::id() } } put!() }}";
    let calls = under("feature = \"a\"", "pub fn one() -> u32 { put!() }\n")
        + &under("feature = \"b\"", "pub fn two() -> u32 { put!() }\n");
    let source = format!("macro_rules! put {{ {again} }}\n{calls}");
    assert_eq!(
        banned(&compiled(&[("src/lib.rs", &source)]), &[ID]),
        [format!("1 {ID}")]
    );
}
