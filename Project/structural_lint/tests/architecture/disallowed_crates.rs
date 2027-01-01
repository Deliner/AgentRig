use super::disallowed::banned;
use super::{Consumer, rust};

const ROOTS: &str = "rust_roots: [src/lib.rs, src/b/mod.rs, src/far/mod.rs]
      rust_crates:
        peer: src/b/mod.rs
        far: src/far/mod.rs";
const BANNED: [&str; 5] = [
    "std::fs::read",
    "std::fs::File",
    "std::process::id",
    "far::limit",
    "far::own::limit",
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

const WITHOUT_THE_NAME: [&str; 11] = [
    "pub use std::process::*;\n",
    "pub use std::process::*;\npub use std::fmt::*;\n",
    "pub use far::*;\n",
    "thread_local! { static LEVEL: u8 = 1; }\npub fn level() -> u8 { LEVEL.with(|level| *level) }\n",
    "macro_rules! made { ($name:ident) => { pub fn $name() {} } }\nmade!(other);\n",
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

const THROUGH_CRATES: [Judged; 39] = [
    Judged {
        source: "pub fn run() -> u8 { peer::one();\nfar::limit }\n",
        peer: "pub fn one() {}\n",
        far: "mod low { pub const limit: u8 = 3; }\npub use low::limit;\n",
        found: &["2 far::limit"],
    },
    Judged {
        source: "use far::*;\npub fn run() -> u8 { peer::one();\nlimit }\n",
        peer: "pub fn one() {}\n",
        far: "mod low { pub const limit: u8 = 3; }\npub use low::*;\n",
        found: &["3 far::limit"],
    },
    Judged {
        source: "pub fn run() -> u8 { peer::one();\nfar::limit::new() }\n",
        peer: "pub fn one() {}\n",
        far: "mod low { pub struct limit; impl limit { pub fn new() -> u8 { 1 } } }\npub use low::limit;\n",
        found: &["2 far::limit::new"],
    },
    Judged {
        source: "pub fn run() -> u8 { peer::one();\nfar::near }\n",
        peer: "pub fn one() {}\n",
        far: "pub mod own { pub const limit: u8 = 3; }\npub use own::limit as near;\n",
        found: &[],
    },
    Judged {
        source: "pub mod page { pub use far::limit; }\npub fn run() -> u8 { peer::one();\npage::limit }\n",
        peer: "pub fn one() {}\n",
        far: "mod low { pub const limit: u8 = 3; }\npub use low::limit;\n",
        found: &["1 far::limit"],
    },
    Judged {
        source: "pub fn run() -> u8 { peer::one() }\n",
        peer: "pub fn one() -> u8 { far::one() }\n",
        far: "mod low { pub const limit: u8 = 3; }\npub use low::limit;\npub fn one() -> u8 { crate::limit }\n",
        found: &[],
    },
    Judged {
        source: "use peer::*;\npub fn run(near: u8) { one();\n#[cfg(windows)] use std::ptr;\n#[cfg(windows)] let _ = ptr::addr_of!(near);\ndrop(near) }\n",
        peer: "pub fn one() {}\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use std::fmt::*;\npub fn run(_: Option<Error>) -> u8 { use peer::*;\nlimit::run() }\n",
        peer: "pub use far::*;\n",
        far: "pub mod limit { pub fn run() -> u8 { 1 } }\n",
        found: &["3 far::limit::run"],
    },
    Judged {
        source: "use std::fmt::*;\nuse peer::*;\npub fn run(_: Option<Error>) -> u8 { limit::run() }\n",
        peer: "pub use far::*;\n",
        far: "pub mod limit { pub fn run() -> u8 { 1 } }\n",
        found: &["3 far::limit::run"],
    },
    Judged {
        source: "use peer::*;\nuse far::*;\npub fn run() -> u8 { limit::run() }\n",
        peer: "pub mod tools {}\n",
        far: "pub mod limit { pub fn run() -> u8 { 1 } }\n",
        found: &["3 far::limit::run"],
    },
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
    Judged {
        source: "pub mod near { #[cfg(unix)] pub mod own { pub const limit: u8 = 1; } pub use far::*; }\n#[cfg(not(unix))] use self::near::own;\nuse self::near::*;\npub fn run() -> u8 { peer::one();\nown::limit }\n",
        peer: "pub fn one() {}\n",
        far: "pub mod own { pub const limit: u8 = 3; }\n",
        found: &["5 far::own::limit"],
    },
    Judged {
        source: "pub mod near { #[cfg(unix)] pub(crate) use far::*; }\n#[cfg(not(unix))] use far::*;\npub fn run() { use self::near::*;\npeer::read(\"a\") }\npub fn two() { ::peer::one(); }\n",
        peer: "pub use std::fs::*;\npub fn one() {}\n",
        far: "pub mod peer { pub fn read(_: &str) {} }\n",
        found: &[],
    },
    Judged {
        source: "pub fn run() -> u8 { peer::one();\n#[cfg(unix)] struct far;\n#[cfg(unix)] impl far { const limit: u8 = 1; }\n{ use far;\n#[cfg(unix)] return far::limit;\n0 } }\n",
        peer: "pub fn one() {}\n",
        far: "pub const limit: u8 = 3;\n",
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

#[test]
fn a_name_that_only_one_of_two_crates_explains_is_judged_by_it() {
    let source = "pub fn run() -> u8 { crate::imp::tools::run() }\n";
    let peer = "pub use std::fmt::*;\npub use other::*;\n";
    let consumer = beside_two_crates(source, peer, "");
    let library = "pub mod a;\n#[cfg(unix)] extern crate peer as imp;\n\
         #[cfg(not(unix))] extern crate std as imp;\n";
    consumer.write("src/lib.rs", library);
    consumer.external("rust: [std, peer, other]");
    let found = banned(&consumer, &["other::tools::run"]);
    assert_eq!(found, ["1 other::tools::run"]);
}

const BESIDE_THE_STANDARD_ONE: [Judged; 19] = [
    Judged {
        source: "use std::*;\npub fn run() { use peer::*;\nfs::read(\"a\") }\n",
        peer: "#[cfg(windows)] pub mod fs { pub fn read(_: &str) {} }\npub use far::*;\n",
        far: "pub mod fs { pub fn read(_: &str) {} }\n",
        found: &[],
    },
    Judged {
        source: "pub mod own { pub mod fs { pub fn read(_: &str) {} } pub mod other { pub fn read(_: &str) {} } }\n\
                 pub mod near { use super::own::other as fs; pub use std::*;\npub fn go() { fs::read(\"a\"); peer::one() } }\n\
                 pub fn run() { use self::own::*; { use self::near::*;\nfs::read(\"a\") } }\n",
        peer: "pub fn one() {}\n",
        far: "",
        found: &[],
    },
    Judged {
        source: "use std::fs::*;\nuse peer::*;\npub fn run() -> bool { one(); read(\"a\").is_ok() }\n",
        peer: "pub fn one() {}\n#[cfg(windows)] pub fn read() {}\n",
        far: "",
        found: &["3 std::fs::read"],
    },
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

// DECISION: D105
#[test]
fn a_crate_that_the_root_renames_is_judged_in_the_builds_without_an_own_name() {
    let module = "pub mod fs { pub fn read(_: &str) {} }\n";
    for own in [
        "#[cfg(windows)] use crate::b as sys;",
        "#[cfg(windows)] pub mod sys { pub mod fs { pub fn read(_: &str) {} } }",
    ] {
        let consumer = rust(&format!(
            "{own}\npub fn run() {{ let _ = sys::fs::read(\"a\"); }}\n"
        ));
        consumer.target(module);
        let library = "extern crate std as sys;\npub mod a;\npub mod b;\n";
        consumer.write("src/lib.rs", library);
        consumer.compiles("src/lib.rs", &[]);
        let found = banned(&consumer, &["std::fs::read"]);
        assert_eq!(found, ["2 std::fs::read"], "{own}");
    }
}
