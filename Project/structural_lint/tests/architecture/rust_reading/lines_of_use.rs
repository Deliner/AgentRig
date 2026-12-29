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
