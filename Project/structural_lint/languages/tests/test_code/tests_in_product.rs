use crate::structural_lint::languages::{analyze, tests::DETACHED};
use crate::structural_lint::rule_identities::{Kind, Structure};
use std::path::Path;

fn compiled(source: &str) -> Vec<String> {
    let analysis = analyze(Path::new("mod.rs"), source, DETACHED).unwrap();
    assert_eq!(analysis.parse_error, None);
    analysis
        .measurements
        .into_iter()
        .filter(|item| item.kind == Kind::Structure(Structure::TestsInProduct))
        .map(|item| format!("{}:{}", item.line, item.symbol))
        .collect()
}

#[test]
fn rust_flags_tests_directories_that_a_build_other_than_the_test_build_compiles() {
    let cases = [
        ("mod tests;", vec!["1:tests"]),
        ("pub mod tests;", vec!["1:tests"]),
        (
            "#[cfg(any(test, feature = \"testing\"))]\npub mod tests;",
            vec!["2:tests"],
        ),
        ("#[cfg(feature = \"testing\")]\nmod tests;", vec!["2:tests"]),
        (
            "#[path = \"tests/world.rs\"]\nmod world;",
            vec!["2:tests/world.rs"],
        ),
        ("#[cfg(test)]\nmod tests;", vec![]),
        ("#[cfg(all(test, feature = \"slow\"))]\nmod tests;", vec![]),
        (
            "#[cfg(test)]\n#[path = \"tests/world.rs\"]\nmod world;",
            vec![],
        ),
        ("#[cfg(test)]\nmod checks {\n    mod tests;\n}", vec![]),
        ("mod latest;\nmod testing;", vec![]),
    ];
    for (source, expected) in cases {
        assert_eq!(compiled(source), expected, "{source}");
    }
}
