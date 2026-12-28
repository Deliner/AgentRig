use super::namesakes::{outgoing, outgoing_of, used_outside};
use crate::structural_lint::tests::architecture::disallowed_crates::{
    beside_two_crates, compile_with_two_crates,
};
use crate::structural_lint::tests::architecture::rust;
use serde_json::json;
use std::collections::BTreeSet;

const BASE: (&str, &str) = (
    "src/base/mod.rs",
    "pub mod tools { pub fn run() -> u8 { 1 } }\n",
);
const WORDS: (&str, &str) = (
    "src/words/mod.rs",
    "pub mod tools { pub fn run() -> u8 { 2 } }\n",
);

#[test]
fn a_file_uses_the_module_that_its_wildcards_bring_first() {
    let child = (
        "src/app/inner.rs",
        "use super::*;\npub use crate::words::*;\n",
    );
    let ways = ["use crate::base::*;\n", "pub use self::inner::*;\n"];
    let backward = ways.iter().rev().copied();
    for (wildcards, line) in [(ways.concat(), 1), (String::from_iter(backward), 2)] {
        let app = format!("{wildcards}mod inner;\npub fn run() -> u8 {{ tools::run() }}\n");
        let used = json!({
            "src/base": [
                format!("src/app/mod.rs:{line} uses src/base/mod.rs"),
                "src/app/mod.rs:4 uses src/base/mod.rs",
            ],
            "src/words": ["src/app/inner.rs:2 uses src/words/mod.rs"],
        });
        let library = "pub mod app; pub mod base; pub mod words;\n";
        assert_eq!(
            outgoing_of(library, &app, &[BASE, WORDS, child]),
            used,
            "{app}"
        );
    }
}

#[test]
fn a_disputed_name_is_no_witness_of_itself() {
    let store = (
        "src/store/mod.rs",
        "use crate::base::*;\npub use crate::words::*;\n",
    );
    let second = (
        "src/second/mod.rs",
        "pub use crate::store::*;\npub use crate::third::*;\n",
    );
    let third = ("src/third/mod.rs", "pub use crate::store::*;\n");
    let library = "pub mod app; pub mod base; pub mod parser; pub mod second; pub mod store; \
         pub mod third; pub mod words;\n";
    let app = "use crate::parser::*;\nuse crate::base::*;\npub fn run() -> u8 { tools::run() }\n";
    for parser in [
        "pub use crate::store::*;\npub use crate::second::*;\n",
        "pub mod lexer { pub use super::*; }\npub use self::lexer::*;\npub use crate::store::*;\n",
    ] {
        let entry = ("src/parser/mod.rs", parser);
        let used = json!({
            "src/base": ["src/app/mod.rs:2 uses src/base/mod.rs", "src/app/mod.rs:3 uses src/base/mod.rs"],
            "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
        });
        let directories = [BASE, WORDS, store, second, third, entry];
        assert_eq!(outgoing_of(library, app, &directories), used, "{parser}");
    }
}

#[test]
fn a_file_that_brings_the_name_first_is_no_rival_of_it() {
    let parent = "pub mod inner { pub use crate::base::*; use super::*; }\n\
         use crate::base::*;\npub use crate::words::*;\n";
    let library = "pub mod app; pub mod base; pub mod parser; pub mod words;\n";
    let app = "pub fn run() -> u8 { crate::parser::inner::tools::run() }\n";
    let used = json!({"src/base": ["src/app/mod.rs:1 uses src/base/mod.rs"]});
    let directories = [BASE, WORDS, ("src/parser/mod.rs", parent)];
    assert_eq!(outgoing_of(library, app, &directories), used);
}

#[test]
fn a_disputed_name_is_found_among_files_that_all_bring_each_other() {
    let count = 12;
    let parser = String::from_iter((0..count).map(|own| {
        let others = (0..count).filter(|other| *other != own).map(|other| {
            let access = ["", "pub "][(own + other) % 2];
            format!("{access}use super::m{other}::*; ")
        });
        let others = String::from_iter(others);
        format!("pub mod m{own} {{ use crate::base::*; pub use crate::words::*; {others}}}\n")
    }));
    let library = "pub mod app; pub mod base; pub mod parser; pub mod words;\n";
    let app =
        "use crate::parser::m0::*;\nuse crate::base::*;\npub fn run() -> u8 { tools::run() }\n";
    let used = json!({
        "src/base": ["src/app/mod.rs:2 uses src/base/mod.rs", "src/app/mod.rs:3 uses src/base/mod.rs"],
        "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
    });
    let directories = [BASE, WORDS, ("src/parser/mod.rs", parser.as_str())];
    assert_eq!(outgoing_of(library, app, &directories), used);
}

#[test]
fn a_name_brought_under_another_name_is_a_rival_too() {
    let directory = [
        (
            "src/parser/mod.rs",
            "pub mod facade; mod gears; mod lexer; mod reader; mod words;\n",
        ),
        (
            "src/parser/facade.rs",
            "pub use super::words::*;\npub use super::reader::*;\n",
        ),
        (
            "src/parser/gears.rs",
            "pub mod gears { pub fn run() -> u8 { 3 } }\n",
        ),
        (
            "src/parser/lexer.rs",
            "pub mod parse { pub fn run() -> u8 { 2 } }\n",
        ),
        (
            "src/parser/reader.rs",
            "pub use super::gears::gears as parse;\n",
        ),
        (
            "src/parser/words.rs",
            "use super::reader::*;\npub use super::lexer::*;\n",
        ),
    ];
    let app = "pub fn run() -> u8 { crate::parser::facade::parse::run() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/gears.rs"]});
    assert_eq!(outgoing(app, &directory), used);
}

#[test]
fn a_file_that_gets_the_name_back_sooner_than_another_is_no_rival_of_it() {
    let parser = "pub mod head { use super::round::*; pub use crate::words::tools as text; pub use super::tail::*; }\n\
        pub mod tail { pub use super::head::*; pub use crate::base::tools as token; }\n\
        mod names { pub use super::tail::text as token; }\n\
        mod round { pub use super::names::*; pub(crate) use super::head::*; }\n";
    let library = "pub mod app; pub mod base; pub mod parser; pub mod words;\n";
    let directories = [BASE, WORDS, ("src/parser/mod.rs", parser)];
    let first = json!({"src/base": ["src/app/mod.rs:1 uses src/base/mod.rs"]});
    let second = json!({
        "src/base": ["src/app/mod.rs:2 uses src/base/mod.rs"],
        "src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"],
    });
    for (app, used) in [
        (
            "pub fn run() -> u8 { crate::parser::head::token::run() }\n",
            first,
        ),
        (
            "use crate::parser::head::*;\npub fn run() -> u8 { token::run() }\n",
            second,
        ),
    ] {
        assert_eq!(outgoing_of(library, app, &directories), used, "{app}");
    }
}

#[test]
fn a_disputed_module_brings_nothing_to_an_import_by_name() {
    let directories = [
        (
            "src/facade/mod.rs",
            "pub use crate::words::*;\npub use crate::parser::parse as token;\n",
        ),
        ("src/words/mod.rs", "pub enum token { One }\n"),
        (
            "src/parser/mod.rs",
            "pub fn parse() {}\nuse crate::lexer::*;\npub(crate) use crate::base::*;\n",
        ),
        ("src/lexer/mod.rs", "pub(crate) struct parse;\n"),
        ("src/base/mod.rs", "pub mod parse {}\n"),
    ];
    let library = "pub mod app; pub mod base; pub mod facade; pub mod lexer; pub mod parser; pub mod words;\n";
    let app = "pub fn run() -> crate::facade::token { crate::facade::token::One }\n";
    let used = json!({"src/facade": ["src/app/mod.rs:1 uses src/facade/mod.rs"]});
    assert_eq!(outgoing_of(library, app, &directories), used);
}

#[test]
fn a_disputed_name_that_no_other_way_confirms_stays_unknown() {
    let consumer = rust(
        "pub mod parser { pub mod words { pub use super::lexer::*; use super::reader::*; }\n\
         mod lexer { pub mod token { pub fn run() -> u8 { 1 } } }\n\
         mod reader { pub mod token { pub fn run() -> u8 { 2 } } } }\n\
         pub fn run() -> u8 { self::parser::words::token::run() }",
    );
    consumer.rejects("unresolved Rust name");
}

#[test]
fn a_disputed_name_is_judged_anew_for_each_file_that_asks_for_it() {
    let files = [
        (
            "src/parser/mod.rs",
            "pub mod facade; mod agreed; mod plain; mod words; mod lexer; mod reader;\n",
        ),
        ("src/parser/plain.rs", "pub use super::words::*;\n"),
        (
            "src/parser/agreed.rs",
            "pub use super::words::*;\nuse super::lexer::*;\n",
        ),
        (
            "src/parser/words.rs",
            "pub use super::lexer::*;\nuse super::reader::*;\n",
        ),
        (
            "src/parser/lexer.rs",
            "pub mod token { pub fn run() -> u8 { 1 } }\n",
        ),
        (
            "src/parser/reader.rs",
            "pub mod token { pub fn run() -> u8 { 2 } }\n",
        ),
    ];
    let app = "pub fn run() -> u8 { crate::parser::facade::token::run() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/lexer.rs"]});
    for facade in [
        "pub use super::plain::*;\npub use super::agreed::*;\n",
        "pub use super::agreed::*;\npub use super::plain::*;\n",
    ] {
        let directory = [&files[..], &[("src/parser/facade.rs", facade)]].concat();
        assert_eq!(outgoing(app, &directory), used, "{facade}");
    }
}

#[test]
fn a_function_is_known_beside_a_closed_wildcard_that_brings_a_crate_module_of_its_name() {
    let library = "pub mod app; pub mod base; pub mod parser; pub mod words;\n";
    let app = "pub fn run() -> u8 { crate::parser::time() }\n";
    let used = json!({"src/parser": ["src/app/mod.rs:1 uses src/parser/mod.rs"]});
    let lines = ["pub use crate::base::*;\n", "use crate::words::*;\n"];
    for parser in [lines.concat(), [lines[1], lines[0]].concat()] {
        let directories = [
            ("src/base/mod.rs", "pub fn time() -> u8 { 1 }\n"),
            ("src/words/mod.rs", "pub use std::time;\n"),
            ("src/parser/mod.rs", &parser),
        ];
        assert_eq!(outgoing_of(library, app, &directories), used, "{parser}");
    }
}

struct Beside {
    library: &'static str,
    app: &'static str,
    own: &'static str,
    peer: &'static str,
    far: &'static str,
    used: &'static [(usize, &'static str)],
}

const OTHER: &str = "pub fn other() -> u8 { 1 }\n";
const INSIDE: &str = "pub mod tools { pub fn run() -> u8 { 1 } }\n";
const APART: &str = "pub mod tools;\n";
const TOOLS: &str = "pub fn run() -> u8 { 2 }\npub fn tools() -> u8 { 3 }\n";
const FUNCTION: &str = "pub fn tools() -> u8 { 1 }\n";
const OWN: &str = "src/own/mod.rs";
const OWN_TOOLS: &str = "src/own/tools.rs";
const PEER: &str = "src/b/mod.rs";
const PEER_TOOLS: &str = "src/b/tools.rs";
const FAR: &str = "src/far/mod.rs";

const BESIDE: Beside = Beside {
    library: "",
    app: "",
    own: OTHER,
    peer: OTHER,
    far: OTHER,
    used: &[],
};

impl Beside {
    fn holds(&self) {
        let Self {
            library,
            app,
            own,
            peer,
            far,
            used,
        } = self;
        let consumer = beside_two_crates(app, peer, far);
        let named = [("far", "use far::"), ("peer", "peer")];
        let text = [*library, app, peer].concat();
        let named = named.into_iter().filter(|(_, path)| text.contains(path));
        let named = Vec::from_iter(named.map(|(name, _)| name)).join(", ");
        consumer.external(&format!("rust: [std, {named}]"));
        let modules = "pub mod a;\npub mod own;\n";
        consumer.write("src/lib.rs", &format!("{library}{modules}"));
        consumer.write(OWN, own);
        let entries = [(own, OWN_TOOLS), (peer, PEER_TOOLS)].into_iter();
        for (_, file) in entries.filter(|(entry, _)| **entry == APART) {
            consumer.write(file, TOOLS);
        }
        for directory in ["src", "src/own", "src/b"] {
            consumer.contract(directory);
        }
        compile_with_two_crates(&consumer);
        consumer.passes();
        let found = used_outside(&consumer, "src/a");
        let found = found.as_object().unwrap().values();
        let found = found.flat_map(|edges| edges.as_array().unwrap());
        let found = BTreeSet::from_iter(found.map(|edge| edge.as_str().unwrap().to_owned()));
        let used = used
            .iter()
            .map(|(line, file)| format!("src/a/mod.rs:{line} uses {file}"));
        assert_eq!(
            found,
            BTreeSet::from_iter(used),
            "{library}{app}{own}{peer}{far}"
        );
    }
}

const NEARER: [Beside; 7] = [
    Beside {
        app: "use peer::*;\npub fn run() -> u8 { use far::*;\ntools::run() }\n",
        peer: APART,
        far: INSIDE,
        used: &[(1, PEER), (2, FAR), (3, FAR)],
        ..BESIDE
    },
    Beside {
        app: "use crate::own::*;\npub fn run() -> u8 { use far::*;\ntools::run() }\n",
        own: APART,
        far: INSIDE,
        used: &[(1, OWN), (2, FAR), (3, FAR)],
        ..BESIDE
    },
    Beside {
        app: "use crate::own::tools;\npub fn run() -> u8 { use far::*;\ntools::run() }\n",
        own: APART,
        far: INSIDE,
        used: &[(1, OWN_TOOLS), (2, FAR), (3, FAR)],
        ..BESIDE
    },
    Beside {
        app: "use crate::own as tools;\npub fn run() -> u8 { use far::*;\ntools::run() }\n",
        far: INSIDE,
        used: &[(1, OWN), (2, FAR), (3, FAR)],
        ..BESIDE
    },
    Beside {
        app: "pub fn run() -> u8 { use crate::own::tools; {\nuse far::*;\ntools::run() } }\n",
        own: APART,
        far: INSIDE,
        used: &[(1, OWN_TOOLS), (2, FAR), (3, FAR)],
        ..BESIDE
    },
    Beside {
        app: "pub struct Held;\npub fn run() -> u8 { use far::*;\nHeld::run() }\n",
        far: "pub struct Held; impl Held { pub fn run() -> u8 { 1 } }\n",
        used: &[(2, FAR), (3, FAR)],
        ..BESIDE
    },
    Beside {
        app: "pub fn run() -> u8 { use far::*;\nuse peer::*;\ntools::run() }\n",
        far: INSIDE,
        used: &[(1, FAR), (2, PEER), (3, FAR)],
        ..BESIDE
    },
];

#[test]
fn a_nearer_wildcard_of_a_local_crate_hides_what_the_code_around_names() {
    for beside in NEARER {
        beside.holds();
    }
}

const GIVEN_BY_A_CRATE: [Beside; 8] = [
    Beside {
        app: "pub fn run() -> u8 { use crate::own::*; {\nuse peer::*;\ntools::run() } }\n",
        own: "pub(crate) use std::fmt::*;\n",
        peer: APART,
        used: &[(1, OWN), (2, PEER), (3, PEER_TOOLS)],
        ..BESIDE
    },
    Beside {
        app: "use crate::own::*;\npub fn run() -> u8 { use peer::*;\ntools::run() }\n",
        own: "pub(crate) use std::fmt::*;\n",
        peer: APART,
        used: &[(1, OWN), (2, PEER), (3, PEER_TOOLS)],
        ..BESIDE
    },
    Beside {
        app: "pub fn run() -> u8 { use crate::own::*; {\nuse peer::*; use far::*;\ntools::run() } }\n",
        own: "pub(crate) use std::fmt::*;\n",
        peer: APART,
        used: &[(1, OWN), (2, PEER), (2, FAR), (3, PEER_TOOLS)],
        ..BESIDE
    },
    Beside {
        library: "extern crate far as tools;\n",
        app: "pub fn run() -> u8 { use peer::*;\ntools::run() }\n",
        peer: APART,
        far: TOOLS,
        used: &[(1, PEER), (2, PEER_TOOLS)],
        ..BESIDE
    },
    Beside {
        app: "pub fn run() -> u8 { use super::*; use peer::*;\nfar::run() }\n",
        peer: "pub mod far { pub fn run() -> u8 { 1 } }\n",
        far: TOOLS,
        used: &[(1, "src/lib.rs"), (1, PEER), (2, PEER)],
        ..BESIDE
    },
    Beside {
        app: "use peer::*;\npub fn run() -> u8 {\nfar::run() }\n",
        peer: "pub mod far { pub fn run() -> u8 { 1 } }\n",
        far: TOOLS,
        used: &[(1, PEER), (3, PEER)],
        ..BESIDE
    },
    Beside {
        app: "use peer::tools::{self as peer};\npub fn run() -> u8 {\npeer::tools() }\n",
        peer: APART,
        used: &[(1, PEER_TOOLS), (3, PEER_TOOLS)],
        ..BESIDE
    },
    Beside {
        library: "#[cfg(unix)] extern crate far as imp;\n#[cfg(not(unix))] extern crate peer as imp;\n",
        app: "pub fn run() -> u8 {\nimp::other() }\n",
        peer: "pub use far::other;\n",
        used: &[(2, FAR), (2, PEER)],
        ..BESIDE
    },
];

#[test]
fn a_module_that_a_local_crate_gives_is_known_beside_other_crates() {
    for beside in GIVEN_BY_A_CRATE {
        beside.holds();
    }
}

const FUNCTION_OF_A_CRATE: [Beside; 8] = [
    Beside {
        app: "pub mod tools { pub fn run() -> u8 { 1 } }\n\
              pub fn run() -> u8 { use peer::tools;\ntools() + tools::run() }\n",
        peer: FUNCTION,
        used: &[(2, PEER)],
        ..BESIDE
    },
    Beside {
        app: "use crate::own::tools;\npub fn run() -> u8 { use peer::tools;\n\
              tools() + tools::run() }\n",
        own: APART,
        peer: FUNCTION,
        used: &[(1, OWN_TOOLS), (2, PEER), (3, OWN_TOOLS)],
        ..BESIDE
    },
    Beside {
        app: "pub fn run() -> u8 { use peer::tools; use crate::own::*;\n\
              tools() + tools::run() }\n",
        own: APART,
        peer: FUNCTION,
        used: &[(1, OWN), (1, PEER), (2, OWN_TOOLS)],
        ..BESIDE
    },
    Beside {
        app: "use crate::own::tools;\npub fn run() -> u8 { #[cfg(unix)] use peer::tools;\n\
              tools::run() }\n",
        own: APART,
        peer: FUNCTION,
        used: &[(1, OWN_TOOLS), (2, PEER), (3, OWN_TOOLS)],
        ..BESIDE
    },
    Beside {
        app: "use far::*;\npub fn run() -> usize { use std::collections::*;\n\
              hash_map::HashMap::<(), ()>::new().len() }\n",
        far: "pub fn hash_map() -> u8 { 1 }\n",
        used: &[(1, FAR)],
        ..BESIDE
    },
    Beside {
        app: "use far::*;\npub fn run() -> usize { use std::collections::*;\n\
              hash_map::HashMap::<(), ()>::new().len() }\n",
        used: &[(1, FAR)],
        ..BESIDE
    },
    Beside {
        app: "use far::hash_map;\npub fn run() -> usize { use std::collections::*;\n\
              hash_map::HashMap::<(), ()>::new().len() }\n",
        far: "pub fn hash_map() -> u8 { 1 }\n",
        used: &[(1, FAR)],
        ..BESIDE
    },
    Beside {
        app: "use std::ptr;\npub fn run(near: &u8) -> *const u8 { use peer::*;\n\
              ptr::addr_of!(*near) }\n",
        used: &[(2, PEER)],
        ..BESIDE
    },
];

#[test]
fn a_local_crate_without_the_module_hides_no_other_one_of_the_name() {
    for beside in FUNCTION_OF_A_CRATE {
        beside.holds();
    }
}

#[test]
fn a_name_that_a_local_crate_leaves_unknown_is_not_silent_beside_a_standard_wildcard() {
    let app = "use std::fmt::*;\npub fn run() -> u8 { use peer::*; tools::run() }\n";
    let peer = "pub use far::*;\npub use far::inner::*;\n";
    let far = "pub mod tools { pub fn run() -> u8 { 1 } }\npub mod inner { pub fn other() {} }\n";
    let consumer = beside_two_crates(app, peer, far);
    consumer.external("rust: [std, peer, far]");
    compile_with_two_crates(&consumer);
    consumer.rejects("unresolved Rust name tools");
}
