use super::disallowed::banned;
use super::rust;

const ROOTS: &str = "rust_roots: [src/lib.rs, src/b/mod.rs, src/far/mod.rs]
      rust_crates:
        peer: src/b/mod.rs
        far: src/far/mod.rs";
const BANNED: [&str; 4] = [
    "std::fs::read",
    "std::fs::File",
    "std::process::id",
    "far::limit",
];

struct Judged {
    source: &'static str,
    peer: &'static str,
    far: &'static str,
    found: &'static [&'static str],
}

impl Judged {
    // DECISION: D105
    fn holds(&self) {
        let consumer = rust(self.source);
        consumer.write("src/lib.rs", "pub mod a;\n");
        consumer.target(self.peer);
        consumer.write("src/far/mod.rs", self.far);
        consumer.contract("src");
        consumer.contract("src/far");
        consumer.configure("rust_roots: [src/lib.rs]", ROOTS);
        let named = self.peer.contains("far::");
        consumer.external(match named {
            true => "rust: [std, peer, far]",
            false => "rust: [std, peer]",
        });
        consumer.compiles("src/far/mod.rs", &["--crate-name", "far"]);
        consumer.compiles("src/b/mod.rs", &["--crate-name", "peer", "--extern", "far"]);
        consumer.compiles("src/lib.rs", &["--extern", "peer"]);
        let found = banned(&consumer, &BANNED);
        let Self {
            source, peer, far, ..
        } = self;
        assert_eq!(found, self.found, "{source}{peer}{far}");
    }
}

const WITHOUT_THE_NAME: [&str; 12] = [
    "pub use std::process::*;\n",
    "pub use std::process::*;\npub use std::fmt::*;\n",
    "pub use far::*;\n",
    "thread_local! { static LEVEL: u8 = 1; }\npub fn level() -> u8 { LEVEL.with(|level| *level) }\n",
    "macro_rules! made { ($name:ident) => { pub fn $name() {} } }\nmade!(other);\n",
    "macro_rules! made { ($name:ident) => { impl $name { pub fn read(&self) {} } } }\npub struct Held;\nmade!(Held);\n",
    "macro_rules! made { () => { pub fn read() {} } }\nmacro_rules! other { () => { pub fn near() {} } }\nother!();\npub mod inner { made!(); }\n",
    "pub mod read { pub fn one() {} }\n",
    "pub(crate) fn read() {}\n",
    "fn read() {}\n",
    "mod inner { pub fn read() {} }\npub(crate) use inner::read;\n",
    "mod inner { pub fn read() {} }\npub(crate) use inner::*;\n",
];

// DECISION: D105
#[test]
fn a_wildcard_of_a_crate_that_does_not_give_the_name_hides_no_disallowed_one() {
    let beside = "use std::fs::*;\nuse peer::*;\npub fn run() -> bool { read(\"a\").is_ok() }\n";
    let inside = "use std::fs::*;\npub fn run() -> bool { use peer::*;\nread(\"a\").is_ok() }\n";
    for source in [beside, inside] {
        for peer in WITHOUT_THE_NAME {
            let judged = Judged {
                source,
                peer,
                far: "pub fn other() {}\n",
                found: &["3 std::fs::read"],
            };
            judged.holds();
        }
    }
}

const THROUGH_CRATES: [Judged; 20] = [
    Judged {
        source: "use peer::*;\npub fn run() -> bool { read(\"a\").is_ok() }\n",
        peer: "pub use far::*;\n",
        far: "pub use std::fs::*;\n",
        found: &["2 std::fs::read"],
    },
    Judged {
        source: "use peer::*;\npub fn run() -> bool { read(\"a\").is_ok() }\n",
        peer: "extern crate std as own;\npub use own::fs::*;\n",
        far: "",
        found: &["2 std::fs::read"],
    },
    Judged {
        source: "use std::fs::*;\nuse peer::Kind::*;\npub fn run() -> bool { drop(One); read(\"a\").is_ok() }\n",
        peer: "pub enum Kind { One }\n",
        far: "",
        found: &["3 std::fs::read"],
    },
    Judged {
        source: "use std::fs::*;\npub mod inner { use super::*; use peer::*;\npub fn run() -> bool { read(\"a\").is_ok() } }\n",
        peer: "pub use std::process::*;\n",
        far: "",
        found: &["3 std::fs::read"],
    },
    Judged {
        source: "use std::fs::*;\nuse peer::*;\npub fn run(_: &File) {}\n",
        peer: "pub fn File() {}\n",
        far: "",
        found: &["3 std::fs::File"],
    },
    Judged {
        source: "use std::fs::*;\npub fn run() -> bool { use peer::*;\nread(\"a\").is_ok() }\n",
        peer: "pub fn read(_: &str) -> Result<u8, u8> { Ok(1) }\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use std::fs::*;\npub fn run() -> bool { use peer::*;\nread(\"a\").is_ok() }\n",
        peer: "pub use far::*;\n",
        far: "pub fn read(_: &str) -> Result<u8, u8> { Ok(1) }\n",
        found: &[],
    },
    Judged {
        source: "use std::fs::*;\npub fn run() -> bool { use peer::*;\nread(\"a\").is_ok() }\n",
        peer: "pub use far::read;\n",
        far: "pub fn read(_: &str) -> Result<u8, u8> { Ok(1) }\n",
        found: &[],
    },
    Judged {
        source: "use std::fs::*;\npub fn run() -> bool { use peer::*;\nread(\"a\").is_ok() }\n",
        peer: "macro_rules! made { ($name:ident) => { pub fn $name(_: &str) -> Result<u8, u8> { Ok(1) } } }\nmade!(read);\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use std::fs::*;\npub fn run() -> bool { use peer::*;\nread(\"a\").is_ok() }\n",
        peer: "macro_rules! made { () => { pub fn read(_: &str) -> Result<u8, u8> { Ok(1) } } }\nmacro_rules! outer { () => { made!(); } }\nouter!();\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use peer::*;\npub fn run() -> bool { read(\"a\").is_ok() }\n",
        peer: "pub use std::fs::read;\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use peer::read;\npub fn run() -> bool { read(\"a\").is_ok() }\n",
        peer: "pub use std::fs::read;\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "pub fn run() -> bool { peer::read(\"a\").is_ok() }\n",
        peer: "pub use std::fs::read;\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use peer::*;\npub fn run() -> bool { read(\"a\").is_ok() }\n",
        peer: "pub use far::*;\n",
        far: "\npub use std::fs::read;\n",
        found: &["2 std::fs::read"],
    },
    Judged {
        source: "use std::process::*;\npub fn run() -> u32 { use peer::*; id() }\n",
        peer: "pub fn id() -> u32 { 7 }\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use peer::*;\npub fn run() -> u32 { id() }\n",
        peer: "pub fn id() -> u32 { 7 }\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use std::process::*;\npub fn run() -> u32 { use peer::*; id() }\n",
        peer: "pub fn value() -> u32 { 7 }\n",
        far: "",
        found: &["2 std::process::id"],
    },
    Judged {
        source: "use peer::*;\npub fn run() -> u32 { id() }\n",
        peer: "pub use std::process::*;\n",
        far: "",
        found: &["2 std::process::id"],
    },
    Judged {
        source: "#[cfg(unix)] extern crate peer as imp;\n#[cfg(not(unix))] extern crate far as imp;\nuse self::imp::*;\npub fn run() -> bool { read(\"a\").is_ok() }\n",
        peer: "pub use far::other;\npub fn read(_: &str) -> Result<u8, u8> { Ok(1) }\n",
        far: "pub fn other() {}\npub use std::fs::*;\n",
        found: &["4 std::fs::read"],
    },
    Judged {
        source: "use peer::*;\npub fn run(value: u8) -> u8 { match value { 0..=limit => limit, _ => 2 } }\n",
        peer: "pub use far::*;\n",
        far: "pub const limit: u8 = 3;\n",
        found: &["2 far::limit"],
    },
];

// DECISION: D105
#[test]
fn a_ban_knows_what_a_wildcard_of_a_local_crate_brings() {
    for judged in THROUGH_CRATES {
        judged.holds();
    }
}
