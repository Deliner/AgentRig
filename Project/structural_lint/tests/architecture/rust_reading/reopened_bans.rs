use crate::structural_lint::tests::architecture::disallowed::banned;
use crate::structural_lint::tests::architecture::disallowed_crates::{
    beside_two_crates, compile_with_two_crates,
};

struct Reopened {
    source: &'static str,
    peer: &'static str,
    far: &'static str,
    banned: &'static [&'static str],
    found: &'static [&'static str],
}

const LOW: &str = "pub fn old() {}\npub struct Old;\nimpl Old { pub fn new() {} }\n";
const EXPORTED: &str = "mod low { #[macro_export] macro_rules! shout { () => {} } }\n";

const BY_ANOTHER_NAME: [Reopened; 29] = [
    Reopened {
        source: "pub fn run<T: peer::up::Up>() { T::go() }\n",
        peer: "pub trait Go { fn go() {} }\npub mod up { use super::Go; pub trait Up: Go {} }\n",
        far: "",
        banned: &["peer::Go::go"],
        found: &["1 peer::Go::go"],
    },
    Reopened {
        source: "pub fn run<T: peer::up::Up>() { T::go() }\n",
        peer: "pub trait Go { fn go() {} }\npub mod up { use super::*; pub trait Up: Go {} }\n",
        far: "",
        banned: &["peer::Go::go"],
        found: &["1 peer::Go::go"],
    },
    Reopened {
        source: "pub fn run<T: peer::Up>() { T::go() }\n",
        peer: "pub trait Go { fn go() {} }\npub trait Up: Go {}\n",
        far: "",
        banned: &["peer::Go::go"],
        found: &["1 peer::Go::go"],
    },
    Reopened {
        source: "pub fn run() { r#peer::old() }\n",
        peer: "pub fn old() {}\n",
        far: "",
        banned: &["peer::old"],
        found: &["1 peer::old"],
    },
    Reopened {
        source: "use std::prelude::v1::*;\npub fn run(one: String) -> String { one }\n",
        peer: "",
        far: "",
        banned: &["std::prelude"],
        found: &["1 std::prelude::v1"],
    },
    Reopened {
        source: "pub fn run() -> u32 { peer::id() }\n",
        peer: "pub use far::id;\n",
        far: "pub use std::process::id;\n",
        banned: &["far::id"],
        found: &[],
    },
    Reopened {
        source: "pub fn run() { peer::old() }\n",
        peer: "pub mod low { pub fn old() {} }\npub use low::old;\n",
        far: "",
        banned: &["peer::low"],
        found: &[],
    },
    Reopened {
        source: "pub fn run() -> u32 { peer::id() }\n",
        peer: "pub use std::process::id;\n",
        far: "",
        banned: &["peer::id"],
        found: &["1 peer::id"],
    },
    Reopened {
        source: "pub fn run() -> u32 { peer::process::id() }\n",
        peer: "pub use std::process;\n",
        far: "",
        banned: &["peer::process"],
        found: &["1 peer::process::id"],
    },
    Reopened {
        source: "pub fn run() { peer::old() }\n",
        peer: "pub use far::old;\n",
        far: LOW,
        banned: &["peer::old"],
        found: &["1 peer::old"],
    },
    Reopened {
        source: "pub fn run() { peer::old() }\n",
        peer: "pub use far::old;\n",
        far: LOW,
        banned: &["far::old"],
        found: &[],
    },
    Reopened {
        source: "pub fn run() { peer::old() }\n",
        peer: "pub use far::*;\n",
        far: LOW,
        banned: &["peer"],
        found: &["1 peer::old"],
    },
    Reopened {
        source: "pub fn run() { peer::old() }\n",
        peer: "pub use far::*;\n",
        far: LOW,
        banned: &["far::old"],
        found: &["1 far::old"],
    },
    Reopened {
        source: "pub fn run() { peer::far::Old::new() }\n",
        peer: "pub use far;\n",
        far: LOW,
        banned: &["peer::far"],
        found: &["1 peer::far::Old::new"],
    },
    Reopened {
        source: "use peer::Old;\npub fn run() { Old::new() }\n",
        peer: "pub use far::Old;\n",
        far: LOW,
        banned: &["peer::Old::new"],
        found: &["2 peer::Old::new"],
    },
    Reopened {
        source: "pub mod page { pub use peer::old; }\npub fn run() { page::old() }\n",
        peer: "pub use far::old;\n",
        far: LOW,
        banned: &["peer::old"],
        found: &["1 peer::old"],
    },
    Reopened {
        source: "use peer::*;\npub fn run() { old() }\n",
        peer: "pub use far::old;\n",
        far: LOW,
        banned: &["peer"],
        found: &["1 peer"],
    },
    Reopened {
        source: "use peer::*;\npub fn run() { old() }\n",
        peer: "mod low { pub fn old() {} }\npub use low::*;\n",
        far: "",
        banned: &["peer"],
        found: &["1 peer"],
    },
    Reopened {
        source: "use std::process::*;\nuse peer::*;\npub fn run() -> u32 { id() }\n",
        peer: "pub use std::process::id;\n",
        far: "",
        banned: &["peer::id"],
        found: &["3 peer::id"],
    },
    Reopened {
        source: "use peer::*;\nuse std::process::*;\npub fn run() -> u32 { id() }\n",
        peer: "pub use std::process::id;\n",
        far: "",
        banned: &["peer::id"],
        found: &["3 peer::id"],
    },
    Reopened {
        source: "pub fn run<T: peer::Go>() { T::go() }\n",
        peer: "pub use far::Go;\n",
        far: "pub trait Go { fn go() {} }\n",
        banned: &["peer::Go"],
        found: &["1 peer::Go"],
    },
    Reopened {
        source: "pub fn run() { peer::shout!(); }\n",
        peer: EXPORTED,
        far: "",
        banned: &["peer::shout"],
        found: &["1 peer::shout"],
    },
    Reopened {
        source: "pub fn run() { peer::shout!(); }\n",
        peer: EXPORTED,
        far: "",
        banned: &["peer::low::shout"],
        found: &[],
    },
    Reopened {
        source: "use peer::shout;\npub fn run() { shout!(); }\n",
        peer: "pub use far::shout;\n",
        far: EXPORTED,
        banned: &["far::shout", "peer::shout"],
        found: &["1 peer::shout"],
    },
    Reopened {
        source: "pub fn run() { peer::far::old() }\n",
        peer: "pub extern crate far;\n",
        far: LOW,
        banned: &["peer::far::old"],
        found: &["1 peer::far::old"],
    },
    Reopened {
        source: "pub fn run() -> u32 { peer::own::process::id() }\n",
        peer: "pub extern crate std as own;\n",
        far: "",
        banned: &["peer::own"],
        found: &["1 peer::own::process::id"],
    },
    Reopened {
        source: "pub fn run() { far::shout!(); }\n",
        peer: "",
        far: "#[macro_export] macro_rules! shout { () => { $crate::old() } }\npub fn old() {}\n",
        banned: &["far::old"],
        found: &[],
    },
    Reopened {
        source: "pub fn run() { peer::old() }\n",
        peer: "pub use far::*;\n",
        far: LOW,
        banned: &["far::old", "peer::old"],
        found: &["1 far::old"],
    },
    Reopened {
        source: "use peer::low::*;\npub fn run() { old(); new() }\n",
        peer: "pub use far::low;\n",
        far: "pub mod low { pub fn old() {} pub fn new() {} }\n",
        banned: &["peer::low"],
        found: &["1 peer::low"],
    },
];

// DECISION: D105
#[test]
fn a_ban_knows_the_name_under_which_an_own_crate_opens_a_thing() {
    for Reopened {
        source,
        peer,
        far,
        banned: paths,
        found: expected,
    } in BY_ANOTHER_NAME
    {
        let consumer = beside_two_crates(source, peer, far);
        consumer.external("rust: [std, peer, far]");
        compile_with_two_crates(&consumer);
        let found = banned(&consumer, paths);
        assert_eq!(found, expected, "{source}{peer}{far}{paths:?}");
    }
}

#[test]
fn a_crate_that_only_a_serde_attribute_names_is_known() {
    let source = "#[derive(serde::Deserialize)] pub struct Value { #[serde(default = \"peer::old\")] x: u8 }\n";
    let consumer = beside_two_crates(source, "pub fn old() -> u8 { 1 }\n", "");
    consumer.external("rust: [std, serde, peer]");
    assert_eq!(banned(&consumer, &["peer::old"]), ["1 peer::old"]);
}
