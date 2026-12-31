use super::project::{used, written};
use crate::structural_lint::tests::architecture::INCOMPLETE;
use serde_json::{Map, Value, json};

const LIB: (&str, &str) = (
    "src/lib.rs",
    "#[macro_use] pub mod far; pub mod low; pub mod top;\n",
);
const FAR: &str = "pub fn read(_: &str) {}\n";
const LOW: &str = "pub fn go() {}\npub mod deep { pub fn go() {} }\npub mod lone { pub fn go() {} }\npub mod pair { pub fn go() {} }\n";
const MAKING: &str = "pub trait Low { fn make() -> u8 { 1 } }\n";

struct Lines {
    low: &'static str,
    far: &'static str,
    top: &'static str,
    of_low: &'static [usize],
    of_far: &'static [usize],
}

impl Lines {
    const fn of_low(low: &'static str, top: &'static str, of_low: &'static [usize]) -> Self {
        Self {
            low,
            far: FAR,
            top,
            of_low,
            of_far: &[],
        }
    }

    fn files(&self) -> [(&str, &str); 4] {
        let Self { low, far, top, .. } = *self;
        [
            LIB,
            ("src/low/mod.rs", low),
            ("src/far/mod.rs", far),
            ("src/top/mod.rs", top),
        ]
    }

    fn hold(&self) {
        let mut expected = Map::new();
        for (directory, lines) in [("src/low", self.of_low), ("src/far", self.of_far)] {
            let uses = lines
                .iter()
                .map(|line| format!("src/top/mod.rs:{line} uses {directory}/mod.rs"));
            let uses = Vec::from_iter(uses);
            let is_used = !uses.is_empty();
            if is_used {
                expected.insert(directory.to_owned(), json!(uses));
            }
        }
        let found = used(&self.files(), "src/top");
        assert_eq!(found, Value::Object(expected), "{}{}", self.low, self.top);
    }
}

fn all_hold(cases: &[Lines]) {
    for case in cases {
        case.hold();
    }
}

#[test]
fn a_name_below_a_type_counts_where_a_bound_surely_takes_the_trait_that_has_it() {
    let making = "pub trait Low { fore::pass! { fn make() -> u8; } }\n";
    all_hold(&[
        Lines::of_low(
            MAKING,
            "pub trait Near { fn near() -> u8; }\nimpl<T: crate::low::Low> Near for T { fn near() -> u8 {\nSelf::make() } }\n",
            &[2, 3],
        ),
        Lines::of_low(
            making,
            "use crate::low::Low;\npub fn run<T: Low>() -> u8 {\nT::make() }\n",
            &[1, 3],
        ),
        Lines::of_low(
            "pub trait Low: Default {}\n",
            "use crate::low::Low;\npub fn run<T: Low>() -> T {\nT::default() }\n",
            &[1, 3],
        ),
        Lines::of_low(
            MAKING,
            "use crate::low::Low;\npub fn run<T: Low>() {\nfore::json!(T::make()); }\n",
            &[1, 3],
        ),
    ]);
}

#[test]
fn a_name_below_a_type_that_another_bound_or_the_type_may_give_counts_on_no_trait() {
    let default = "use crate::low::Low;\npub fn run<T: Low + Default>() -> T {\nT::default() }\n";
    let item = "use crate::low::Low;\npub fn run<T: Low + Iterator>(one: T::Item) -> T::Item {\nlet two: T::Item = one; two }\n";
    let of_itself = "use crate::low::Low;\npub struct Own;\nimpl Own { pub fn new() -> Self { Own } }\nimpl Low for Own { fn make() -> u8 {\nSelf::new(); 1 } }\n";
    let of_the_block = "use crate::low::Low;\npub struct Own;\nimpl Low for Own { fn make() -> u8 {\nlet _ = Self::make as fn() -> u8; 1 } }\n";
    let sized = "pub trait Low: Sized { fn make() -> u8 { 1 } }\n";
    for low in [MAKING, sized] {
        for top in [default, item, of_itself, of_the_block] {
            Lines::of_low(low, top, &[1]).hold();
        }
    }
}

#[test]
fn an_item_of_the_type_itself_is_not_counted_on_the_foreign_trait_of_its_block() {
    let low = "pub use fore::shown::Hash;\n";
    let own = "use crate::low::Hash;\npub struct Own;\nimpl Own { fn count() {} }\nimpl Hash for Own { fn run(&self) {\nSelf::count() } }\n";
    let generic = "use crate::low::Hash;\npub struct Own<T>(T);\nimpl<T: Copy> Own<T> { fn count() {} }\nimpl<T: Copy> Hash for Own<T> { fn run(&self) {\nSelf::count() } }\n";
    let choice = "use crate::low::Hash;\npub enum Own { One }\nimpl Hash for Own { fn run(&self) {\nlet _ = Self::One; } }\n";
    let foreign = "use crate::low::Hash;\npub struct Own;\nimpl Hash for Own { fn run(&self) {\nSelf::given() } }\n";
    for top in [own, generic, choice] {
        Lines::of_low(low, top, &[1]).hold();
    }
    let opened = "use crate::low::Kind;\nimpl fore::shown::Hash for Kind { fn run(&self) {\nSelf::count() } }\n";
    let kind = "pub struct Kind;\nimpl Kind { pub fn count() {} }\n";
    Lines::of_low(kind, opened, &[1, 3]).hold();
    Lines::of_low(low, foreign, &[1, 4]).hold();
}

#[test]
fn an_outside_function_hides_no_module_though_a_file_opens_both_by_one_name() {
    let top = "use fore::lone;\nuse crate::low::*;\npub fn run() {\nlone::go(); lone() }\n";
    for far in [
        "pub use fore::lone;\npub mod lone {}\n",
        "pub use fore::lone as near;\npub mod near {}\n",
        "fore::pass! { pub use fore::lone; pub mod lone {} }\n",
        "pub use fore::lone;\n#[cfg(unix)] pub mod lone {}\n",
    ] {
        let of_low = &[2, 4];
        let case = Lines::of_low(LOW, top, of_low);
        Lines { far, ..case }.hold();
    }
}

#[test]
fn an_outside_module_hides_the_own_one_though_another_build_has_an_own_item_of_its_name() {
    let top = "use fore::pair;\nuse crate::low::*;\npub fn run() { go();\npair::go(); pair() }\n";
    let far = "#[cfg(unix)] pub use fore::pair;\n#[cfg(not(unix))] pub mod pair {}\n";
    let case = Lines::of_low(LOW, top, &[2]);
    Lines { far, ..case }.hold();
}

#[test]
fn a_name_in_the_text_of_a_foreign_macro_stands_as_near_as_the_text() {
    all_hold(&[
        Lines {
            low: LOW,
            far: "pub mod deep { pub fn go() {} }\n",
            top: "use crate::low::*;\nfore::pass! { use crate::far::deep; }\npub fn run() { go();\ndeep::go() }\n",
            of_low: &[1],
            of_far: &[2, 4],
        },
        Lines::of_low(
            LOW,
            "use crate::low::deep;\npub fn run() {\nfore::pass! { mod deep { pub fn go() {} } }\ndeep::go() }\n",
            &[1],
        ),
        Lines::of_low(
            LOW,
            "use crate::low::*;\nfore::none! { mod inner { mod deep {} } }\npub fn run() {\ndeep::go() }\n",
            &[1, 4],
        ),
        Lines::of_low(
            LOW,
            "use crate::low::deep;\npub fn run() {\nfore::none! { if a { mod deep {} } }\ndeep::go() }\n",
            &[1, 4],
        ),
        Lines::of_low(
            LOW,
            "use crate::low::*;\nfore::none! { if a { enum deep {} } else { enum deep {} } }\npub fn run() { go();\ndeep::go() }\n",
            &[1],
        ),
    ]);
}

#[test]
fn a_wildcard_opens_a_name_made_in_a_text_before_a_line_further_out() {
    let far = "fore::pass! { pub mod deep { pub fn go() {} } }\npub fn read() {}\n";
    let top = "fore::pass! { use crate::low::deep; }\npub fn run() {\nuse crate::far::*;\nread(); deep::go() }\n";
    let case = Lines::of_low(LOW, top, &[1]);
    let of_far = &[3];
    Lines {
        far,
        of_far,
        ..case
    }
    .hold();
}

#[test]
fn a_line_in_the_text_of_a_foreign_macro_hides_what_stands_further_out() {
    let fore = "pub mod fore { pub fn go() {} }\n";
    all_hold(&[
        Lines::of_low(
            LOW,
            "pub mod deep { pub fn go() {} }\npub fn run() {\nfore::pass! { use crate::low::deep; }\ndeep::go() }\n",
            &[3, 4],
        ),
        Lines::of_low(
            LOW,
            "pub mod deep { pub fn go() {} }\npub fn run() {\nfore::pass! { use crate::low::*; }\ndeep::go() }\n",
            &[3, 4],
        ),
        Lines::of_low(
            fore,
            "::fore::pass! { use crate::low::fore; }\npub fn run() {\nfore::go() }\n",
            &[1, 3],
        ),
        Lines::of_low(
            LOW,
            "extern crate self as deep;\npub fn run() {\nfore::pass! { use crate::low::deep; }\ndeep::go() }\n",
            &[3, 4],
        ),
        Lines::of_low(
            LOW,
            "extern crate self as deep;\nfore::pass! { use crate::low::*; }\npub fn run() { go();\ndeep::low::go() }\n",
            &[2, 4],
        ),
    ]);
}

#[test]
fn each_line_that_one_macro_body_makes_counts_for_its_own_name() {
    let body = "macro_rules! open { ($($at:ident $name:ident),*) => { $(pub use crate::$at::$name;)* } }\n";
    for (call, kind) in [
        ("open!(low go, far Kind);\n", "Kind"),
        ("open!(low go);\nopen!(far Kind);\n", "Kind"),
        ("open!(low go, far go);\n", "go"),
    ] {
        let far = format!("pub struct {kind} {{ pub size: u8 }}\n");
        let top = format!("{body}{call}pub fn run() {{ go() }}\n");
        let files = [
            LIB,
            ("src/low/mod.rs", LOW),
            ("src/far/mod.rs", &*far),
            ("src/top/mod.rs", &*top),
        ];
        let expected = json!({
            "src/low": ["src/top/mod.rs:1 uses src/low/mod.rs"],
            "src/far": ["src/top/mod.rs:1 uses src/far/mod.rs"],
        });
        assert_eq!(used(&files, "src/top"), expected, "{call}");
    }
}

#[test]
fn a_line_in_a_macro_body_that_names_no_crate_counts_at_the_call() {
    let case = Lines {
        low: LOW,
        far: "macro_rules! put { () => { use super::near; pub fn run() { near::go() } } }\n",
        top: "use crate::low as near;\npub mod inner {\nput!(); }\n",
        of_low: &[1, 3],
        of_far: &[3],
    };
    case.hold();
    assert_eq!(used(&case.files(), "src/far"), json!({}));
}

#[test]
fn a_line_under_a_condition_that_some_system_meets_is_counted() {
    all_hold(&[
        Lines::of_low(
            LOW,
            "#[cfg(all(any(windows, target_os = \"freebsd\"), not(windows)))] pub fn run() { crate::low::go() }\n",
            &[1],
        ),
        Lines::of_low(
            LOW,
            "#[cfg(any(all(windows, target_os = \"linux\"), all(not(windows), target_os = \"freebsd\")))] pub fn run() { crate::low::go() }\n",
            &[1],
        ),
        Lines::of_low(
            LOW,
            "#[cfg(all(target_vendor = \"apple\", target_os = \"linux\"))] pub fn run() { crate::low::go() }\n",
            &[],
        ),
    ]);
}

#[test]
fn a_macro_defined_for_two_builds_is_read_in_both_however_it_is_opened() {
    let far = "pub fn read(_: &str) {}\npub use crate::low as deep;\n";
    let opened = "pub mod inner {\n\
        #[cfg(feature = \"a\")] macro_rules! put { () => { pub fn run() { fake::deep::go() } } }\n\
        #[cfg(not(feature = \"a\"))] macro_rules! put { () => { pub fn run() { fake::read(\"\") } } }\n\
        pub(crate) use put; }\nuse crate::far as fake;\n\
        #[cfg(not(feature = \"b\"))] inner::put! {}\n";
    let exported = "pub mod inner {\n\
        #[cfg(feature = \"a\")] #[macro_export] macro_rules! put { () => { pub fn run() { fake::deep::go() } } }\n\
        #[cfg(not(feature = \"a\"))] #[macro_export] macro_rules! put { () => { pub fn run() { fake::read(\"\") } } } }\n\
        use crate::far as fake;\n\
        #[cfg(not(feature = \"b\"))] crate::put! {}\n";
    for (top, of_far) in [(opened, &[3, 5]), (exported, &[3, 4])] {
        Lines {
            low: LOW,
            far,
            top,
            of_low: &[2],
            of_far,
        }
        .hold();
    }
}

#[test]
fn a_macro_that_an_unknown_crate_should_give_is_told_with_its_line() {
    let consumer = written(&[("src/lib.rs", "use lost::mac;\nmac! {}\n")]);
    consumer.fails(INCOMPLETE);
}

fn used_by_the_hub(hub: &str, ask: &str) -> Value {
    let tested = (
        "src/hub/tests/mod.rs",
        "pub fn run() { super::count::deep() }\n",
    );
    let files = [
        ("src/lib.rs", "pub mod mid; pub mod hub; pub mod ask;\n"),
        ("src/mid/mod.rs", "pub mod count;\npub use count::count;\n"),
        ("src/mid/count.rs", "pub fn count() {}\npub fn deep() {}\n"),
        ("src/hub/mod.rs", hub),
        ("src/ask/mod.rs", ask),
    ];
    let has_a_file = hub.contains("mod tests;");
    let files = files.into_iter().chain(has_a_file.then_some(tested));
    used(&Vec::from_iter(files), "src/hub")
}

#[test]
fn a_line_of_two_meanings_counts_by_no_code_of_another_module_or_a_test() {
    let facade = "pub use crate::mid::count;\n";
    let own = "pub use crate::mid::count;\npub fn run() { count() }\n";
    let own_test = "pub use crate::mid::count;\npub fn run() { count() }\n\
        #[cfg(test)] mod tests { #[test] fn run() { super::count::deep() } }\n";
    let of_a_test = "pub use crate::mid::count;\n\
        #[cfg(test)] mod tests { #[test] fn run() { super::count::deep() } }\n";
    let of_a_file =
        "pub use crate::mid::count;\npub fn run() { count() }\n#[cfg(test)] mod tests;\n";
    let renamed = "macro_rules! open { ($($name:ident),*) => { $(pub use crate::mid::count as $name;)* } } open!(one, two);\npub fn run() { one() }\n";
    let both: &[&str] = &["count.rs", "mod.rs"];
    for (hub, ask, targets) in [
        (facade, "", both),
        (facade, "pub fn run() { crate::hub::count() }\n", both),
        (facade, "pub fn run() { crate::hub::count::deep() }\n", both),
        (
            own,
            "pub fn run() { crate::hub::count::deep() }\n",
            &["mod.rs"],
        ),
        (own_test, "", &["mod.rs"]),
        (of_a_test, "", both),
        (of_a_file, "", &["mod.rs"]),
        (renamed, "", both),
    ] {
        let found = used_by_the_hub(hub, ask);
        let lines = targets
            .iter()
            .map(|target| format!("src/hub/mod.rs:1 uses src/mid/{target}"));
        let expected = Vec::from_iter(lines);
        assert_eq!(found, json!({ "src/mid": expected }), "{hub}{ask}");
    }
}

#[test]
fn a_function_imported_by_the_name_of_a_module_leaves_the_module_known() {
    let top = "use crate::far::*;\nuse crate::low::pair;\nuse crate::low::go as pair;\npub use pair::go;\n";
    let turned = "use crate::low::go as pair;\nuse crate::far::*;\nuse crate::low::pair;\npub use pair::go;\n";
    let outside =
        "use crate::far::*;\nuse crate::low::pair;\nuse fore::lone as pair;\npub use pair::go;\n";
    for (top, of_low, of_far) in [
        (top, &[2, 3, 4][..], &[1]),
        (turned, &[1, 3, 4], &[2]),
        (outside, &[2, 4], &[1]),
    ] {
        Lines {
            low: LOW,
            far: "pub mod pair { pub mod go {} }\n",
            top,
            of_low,
            of_far,
        }
        .hold();
    }
}

#[test]
fn a_line_that_only_an_attribute_or_a_circle_of_lines_leads_to_is_counted() {
    let text = "#[macro_export] macro_rules! text { () => { \"One\" } }\n";
    let deep = "pub mod deep { pub fn run() {} }\n";
    let circle = "pub use self::a::deep;\nmod a { pub use super::deep; pub use crate::low::*; }\n\
        pub fn go() { deep::run() }\n";
    all_hold(&[
        Lines::of_low(
            text,
            "#[cfg_attr(windows, doc = crate::text!())] pub struct Near;\n",
            &[1],
        ),
        Lines::of_low(
            text,
            "#[cfg_attr(windows, cfg_attr(target_pointer_width = \"64\", doc = crate::text!()))] pub struct Near;\n",
            &[1],
        ),
        Lines::of_low(
            "pub use std::prelude::v1::derive as make;\n",
            "#[crate::low::make(Debug)] pub struct Near;\n",
            &[1],
        ),
        Lines::of_low(deep, circle, &[1, 2, 3]),
    ]);
}

#[test]
fn a_line_counts_for_the_file_of_each_build_though_one_takes_the_item_from_outside() {
    Lines {
        low: "#[cfg(unix)] pub mod os { pub use std::os::unix::io::RawFd; }\n\
            #[cfg(not(unix))] pub use crate::far as os;\n",
        far: "pub type RawFd = i32;\n",
        top: "pub use crate::low::os::RawFd;\n",
        of_low: &[1],
        of_far: &[1],
    }
    .hold();
}
