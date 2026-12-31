// DECISION: D225
use super::unopened_pub::{LEXER, LIB, PARSER, PUBLIC, RULE, found, listed, project, unopened};

#[test]
fn a_visible_module_does_not_hide_an_opened_item_of_the_same_name() {
    let files = [
        ("src/lib.rs", LIB),
        (
            PARSER,
            "mod facade;\nmod lexer;\npub use facade::next_token;\n",
        ),
        (
            "src/parser/facade.rs",
            "pub mod next_token {}\npub use super::lexer::next_token;\n",
        ),
        (LEXER, PUBLIC),
    ];
    assert!(found(&files).is_empty());
}

#[test]
fn a_namesake_behind_another_glob_does_not_hide_an_opened_item() {
    let globs = ["pub use super::words::*;\n", "pub use super::lexer::*;\n"];
    for words in [
        "fn next_token() {}\n",
        "use std::mem::drop as next_token;\n",
        "pub struct next_token {}\n",
    ] {
        for facade in [globs.concat(), [globs[1], globs[0]].concat()] {
            let files = [
                ("src/lib.rs", LIB),
                (
                    PARSER,
                    "mod facade;\nmod lexer;\nmod words;\npub use facade::next_token;\n",
                ),
                ("src/parser/facade.rs", &facade),
                ("src/parser/words.rs", words),
                (LEXER, PUBLIC),
            ];
            assert!(found(&files).is_empty(), "{words}{facade}");
        }
    }
}

#[test]
fn a_namesake_of_the_module_in_a_path_does_not_hide_an_opened_item() {
    let words = "use super::words::*;\n";
    let group = "use super::group::*;\n";
    let named = "use super::words::lexer;\n";
    let external = "use std::mem::drop as lexer;\n";
    let orders = [
        [words, group],
        [group, words],
        [named, group],
        [external, group],
    ];
    let function = "pub(super) fn lexer() {}\n";
    let module = "use super::other as lexer;\npub(super) fn word() {}\n";
    for (imports, namesake) in orders
        .iter()
        .map(|order| (order, function))
        .chain(orders[..2].iter().map(|order| (order, module)))
    {
        for opening in ["pub use lexer::next_token;\n", "pub use lexer::*;\n"] {
            let facade = [imports.concat().as_str(), opening].concat();
            let entry = "mod facade;\nmod group;\nmod lexer;\nmod other;\nmod words;\n";
            let files = [
                ("src/lib.rs", LIB),
                (PARSER, &[entry, "pub use facade::next_token;\n"].concat()),
                ("src/parser/facade.rs", &facade),
                ("src/parser/group.rs", "pub(super) use super::lexer;\n"),
                ("src/parser/other.rs", "pub(super) fn next_token() {}\n"),
                ("src/parser/words.rs", namesake),
                (LEXER, PUBLIC),
            ];
            let findings = project(&files).lint();
            assert!(
                findings.iter().all(|item| item.rule != RULE),
                "{facade}{namesake}"
            );
        }
    }
}

#[test]
fn an_item_that_hides_the_name_of_a_wildcard_is_open_through_the_entry() {
    let files = [
        ("src/lib.rs", "pub mod area;\npub mod types;\n"),
        ("src/types/mod.rs", "pub struct Error; pub struct Other;\n"),
        ("src/area/mod.rs", "pub use shop::*; mod shop;\n"),
        (
            "src/area/shop.rs",
            "pub(crate) use crate::types::*; pub struct Error;\n",
        ),
    ];
    let consumer = project(&files);
    consumer.compiles("src/lib.rs", &[]);
    assert_eq!(listed(&consumer), [""; 0]);
}

#[test]
fn a_closed_item_that_hides_a_name_behind_two_facades_closes_it_in_every_order() {
    let hiding = "fn next_token() {}\npub use super::lexer::*;\n";
    for modules in [
        "mod a; mod lexer; mod c;",
        "mod c; mod lexer; mod a;",
        "mod lexer; mod a; mod c;",
    ] {
        let entry = format!("{modules}\npub use self::a::*;\n");
        let files = [
            ("src/lib.rs", LIB),
            (PARSER, entry.as_str()),
            ("src/parser/a.rs", "pub use super::c::*;\n"),
            ("src/parser/c.rs", hiding),
            (LEXER, "pub fn next_token() {}\npub fn far() {}\n"),
        ];
        assert_eq!(found(&files), [unopened(1, "next_token")], "{modules}");
    }
}

#[test]
fn a_closed_wildcard_beside_the_open_one_of_the_same_module_leaves_its_items_open() {
    let lines = ["use self::lexer::*;", "pub use self::lexer::*;"];
    let modules = ["mod a;", "mod lexer;"];
    for order in [
        [modules[0], lines[0], lines[1], modules[1]],
        [modules[0], lines[1], lines[0], modules[1]],
        [modules[1], modules[0], lines[0], lines[1]],
    ] {
        let files = [
            ("src/lib.rs", LIB),
            (PARSER, &order.join("\n")),
            (
                "src/parser/a.rs",
                "pub(super) struct Token;\npub(super) fn scan() {}\n",
            ),
            (LEXER, "pub struct Token;\npub(crate) use super::a::*;\n"),
        ];
        assert!(found(&files).is_empty(), "{order:?}");
    }
}

#[test]
fn a_closed_wildcard_that_gives_another_item_of_the_name_leaves_neither_open() {
    let files = [
        ("src/lib.rs", LIB),
        (
            PARSER,
            "mod a;\nmod lexer;\nuse self::a::*;\npub use self::lexer::*;\n",
        ),
        ("src/parser/a.rs", "pub struct Token;\n"),
        (LEXER, "pub struct Token;\n"),
    ];
    assert_eq!(found(&files).len(), 2);
}

#[test]
fn an_item_whose_name_a_foreign_macro_may_make_beside_it_stays_open() {
    let facade = "pub use super::lexer::*;\next::make! { next_token }\n";
    let consumer = project(&[
        ("src/lib.rs", LIB),
        (PARSER, "mod a;\nmod lexer;\npub use self::a::*;\n"),
        ("src/parser/a.rs", facade),
        (LEXER, PUBLIC),
    ]);
    consumer.external("rust: [std, ext]");
    assert!(listed(&consumer).is_empty());
}
