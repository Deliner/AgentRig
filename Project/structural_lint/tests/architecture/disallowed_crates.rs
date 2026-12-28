use super::disallowed::banned;
use super::{Consumer, rust};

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

pub(super) fn beside_two_crates(source: &str, peer: &str, far: &str) -> Consumer {
    let consumer = rust(source);
    consumer.write("src/lib.rs", "pub mod a;\n");
    consumer.target(peer);
    consumer.write("src/far/mod.rs", far);
    consumer.contract("src");
    consumer.contract("src/far");
    consumer.configure("rust_roots: [src/lib.rs]", ROOTS);
    consumer
}

pub(super) fn compile_with_two_crates(consumer: &Consumer) {
    consumer.compiles("src/far/mod.rs", &["--crate-name", "far"]);
    consumer.compiles("src/b/mod.rs", &["--crate-name", "peer", "--extern", "far"]);
    consumer.compiles("src/lib.rs", &["--extern", "peer", "--extern", "far"]);
}

impl Judged {
    // DECISION: D105
    fn holds(&self) {
        let consumer = beside_two_crates(self.source, self.peer, self.far);
        consumer.external(match [self.source, self.peer].concat().contains("far::") {
            true => "rust: [std, peer, far]",
            false => "rust: [std, peer]",
        });
        compile_with_two_crates(&consumer);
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

const THROUGH_CRATES: [Judged; 26] = [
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
    Judged {
        source: "pub mod page { pub use peer::*; }\npub fn run() { let _ = page::read(\"a\"); }\n",
        peer: "pub use std::fs::*;\n",
        far: "",
        found: &["2 std::fs::read"],
    },
    Judged {
        source: "pub fn run() -> u8 { use peer::low as peer; use peer::deep;\ndeep::run() }\n",
        peer: "pub mod low { pub mod deep { pub fn run() -> u8 { 1 } } }\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "\npub fn run() { let _ = peer::read(\"a\"); }\n",
        peer: "pub use far::*;\n",
        far: "pub use std::fs::*;\n",
        found: &["2 std::fs::read"],
    },
    Judged {
        source: "use std::process::*;\npub fn run() -> u32 { use peer::low::*;\nid() }\n",
        peer: "#[cfg(unix)] pub mod low { pub fn id() -> u32 { 1 } }\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "#[cfg(unix)] extern crate peer as sys;\n#[cfg(not(unix))] extern crate far as sys;\nuse std::fs::*;\npub fn run() -> u8 { use self::sys::read;\nread() }\npub fn far(_: ReadDir) {}\n",
        peer: "pub use far::other;\npub fn read() -> u8 { 1 }\n",
        far: "pub fn other() {}\n",
        found: &[],
    },
    Judged {
        source: "#[cfg(unix)] extern crate peer as sys;\n#[cfg(not(unix))] extern crate far as sys;\npub fn run() -> u8 { self::sys::near() }\n",
        peer: "pub use far::other;\npub fn near() -> u8 { 1 }\n",
        far: "pub fn other() {}\n",
        found: &[],
    },
];

// DECISION: D105
#[test]
fn a_ban_knows_what_a_wildcard_of_a_local_crate_brings() {
    for judged in THROUGH_CRATES {
        judged.holds();
    }
}

// DECISION: D105
#[test]
fn a_ban_goes_through_an_own_facade_into_a_local_crate() {
    let source = "pub mod page;\npub fn run() { let _ = page::read(\"a\"); }\n";
    let consumer = beside_two_crates(source, "pub use std::fs::*;\n", "");
    consumer.write("src/a/page.rs", "pub use peer::*;\n");
    consumer.contract("src/a");
    consumer.external("rust: [std, peer]");
    compile_with_two_crates(&consumer);
    assert_eq!(banned(&consumer, &["std::fs::read"]), ["2 std::fs::read"]);
}

#[test]
fn crates_that_open_each_other_are_judged_once() {
    let source = "use peer::*;\npub fn run() { let _ = read(\"a\"); }\n";
    let consumer = beside_two_crates(source, "pub use far::*;\n", "pub use peer::*;\n");
    consumer.external("rust: [std, peer, far]");
    let found = banned(&consumer, &["std::fs::read"]).concat();
    assert!(found.starts_with("1 directory dependency cycle"), "{found}");
}

const BESIDE_THE_STANDARD_ONE: [Judged; 16] = [
    Judged {
        source: "use peer::*;\npub fn run() -> bool { File::open(\"a\").is_ok() }\n",
        peer: "pub use std::fs::*;\n",
        far: "",
        found: &["2 std::fs::File::open"],
    },
    Judged {
        source: "use std::fs::*;\npub fn run() -> u8 { use peer::*;\nFile::open(\"a\") }\n",
        peer: "pub struct File;\nimpl File { pub fn open(_: &str) -> u8 { 1 } }\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use std::fs::*;\npub fn run() -> u8 { use peer::*;\nlet _ = File; 1 }\n",
        peer: "pub struct File;\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "pub fn run() -> bool { use std::fs::*; use peer::*;\nread(\"a\").is_ok() }\n",
        peer: "pub use std::fs::read;\n",
        far: "",
        found: &["2 std::fs::read"],
    },
    Judged {
        source: "pub fn run() -> bool { use peer::*; use std::fs::*;\nread(\"a\").is_ok() }\n",
        peer: "pub use std::fs::read;\n",
        far: "",
        found: &["2 std::fs::read"],
    },
    Judged {
        source: "pub fn run() -> bool { use std::fs::*; use peer::*;\nFile::open(\"a\").is_ok() }\n",
        peer: "pub use std::fs::File;\n",
        far: "",
        found: &["2 std::fs::File::open"],
    },
    Judged {
        source: "pub fn run() -> bool { use peer::*; use std::fs::*;\nFile::open(\"a\").is_ok() }\n",
        peer: "pub use std::fs::File;\n",
        far: "",
        found: &["2 std::fs::File::open"],
    },
    Judged {
        source: "#[cfg(unix)] use std::fs::*;\n#[cfg(not(unix))] use peer::*;\npub fn run() -> bool { read(\"a\").is_ok() }\n",
        peer: "pub fn read(_: &str) -> Result<u8, u8> { Ok(1) }\n",
        far: "",
        found: &["3 std::fs::read"],
    },
    Judged {
        source: "#[cfg(not(unix))] use peer::*;\n#[cfg(unix)] use std::fs::*;\npub fn run() -> bool { read(\"a\").is_ok() }\n",
        peer: "pub fn read(_: &str) -> Result<u8, u8> { Ok(1) }\n",
        far: "",
        found: &["3 std::fs::read"],
    },
    Judged {
        source: "pub fn run() -> bool { #[cfg(unix)] use std::fs::*; #[cfg(not(unix))] use peer::*;\nread(\"a\").is_ok() }\n",
        peer: "pub fn read(_: &str) -> Result<u8, u8> { Ok(1) }\n",
        far: "",
        found: &["2 std::fs::read"],
    },
    Judged {
        source: "#[cfg(unix)] use far::*;\n#[cfg(not(unix))] use peer::*;\npub fn run() -> u8 { limit }\n",
        peer: "pub const limit: u8 = 4;\n",
        far: "pub const limit: u8 = 3;\n",
        found: &["3 far::limit"],
    },
    Judged {
        source: "#[cfg(not(unix))] use peer::*;\n#[cfg(unix)] use far::*;\npub fn run() -> u8 { limit }\n",
        peer: "pub const limit: u8 = 4;\n",
        far: "pub const limit: u8 = 3;\n",
        found: &["3 far::limit"],
    },
    Judged {
        source: "use peer::*;\npub fn run() -> u8 { use std::fs::*;\nlet _ = File::open(\"a\"); 1 }\n",
        peer: "pub struct File;\nimpl File { pub fn open(_: &str) -> u8 { 1 } }\n",
        far: "",
        found: &["3 std::fs::File::open"],
    },
    Judged {
        source: "use peer::File;\npub fn run() -> u8 { use std::fs::*;\nlet _ = File::open(\"a\"); 1 }\npub fn far(_: File) {}\n",
        peer: "pub struct File;\nimpl File { pub fn open(_: &str) -> u8 { 1 } }\n",
        far: "",
        found: &["3 std::fs::File::open"],
    },
    Judged {
        source: "use peer::Near;\npub fn run() -> u8 { use std::fs::*;\nlet _ = read(\"a\");\nNear::open(\"a\") }\n",
        peer: "pub struct Near;\nimpl Near { pub fn open(_: &str) -> u8 { 1 } }\n",
        far: "",
        found: &["3 std::fs::read"],
    },
    Judged {
        source: "use std::fs::*;\npub fn run() -> bool { use peer::*; use far::*;\nFile::open(\"a\").is_ok() }\n",
        peer: "pub const LIMIT: u8 = 1;\n",
        far: "pub fn File() {}\n",
        found: &["3 std::fs::File::open"],
    },
];

// DECISION: D105
#[test]
fn a_ban_holds_beside_a_local_crate_unless_the_crate_gives_the_name() {
    for judged in BESIDE_THE_STANDARD_ONE {
        judged.holds();
    }
}
