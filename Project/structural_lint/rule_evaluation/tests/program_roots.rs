use super::findings;

const RULE: &str = "id: roots, kind: program-root, target: file, include: ['**/Cargo.toml'], \
    level: error";
const PACKAGE: &str = "[package]\nname = \"tool\"\n";

fn reported(files: &[(&str, &str)]) -> Vec<(String, Option<usize>)> {
    let mut found: Vec<_> = findings(files, RULE)
        .into_iter()
        .map(|(path, line, _)| (path, line))
        .collect();
    found.sort();
    found
}

#[test]
fn a_crate_that_builds_a_program_without_lib_rs_is_reported_at_its_manifest() {
    let manifest = [("tool/Cargo.toml".to_string(), None)];
    let renamed = "[package]\nname = \"tool\"\n[lib]\npath = \"src/tool.rs\"\n";
    let main = ("tool/src/main.rs", "fn main() {}");
    let package = ("tool/Cargo.toml", PACKAGE);
    assert_eq!(reported(&[package, main]), manifest);
    let library = ("tool/src/tool.rs", "");
    assert_eq!(
        reported(&[("tool/Cargo.toml", renamed), main, library]),
        manifest
    );
    assert_eq!(reported(&[package, main, ("tool/src/lib.rs", "")]), []);
    assert_eq!(reported(&[package, ("tool/src/lib.rs", "mod a;")]), []);
}

#[test]
fn every_module_a_program_root_declares_is_reported_at_its_line() {
    let manifest = "[package]\nname = \"tool\"\nedition = \"2024\"\n[[bin]]\nname = \"extra\"\npath = \"extra.rs\"\n";
    let files = [
        ("Cargo.toml", manifest),
        ("src/lib.rs", "mod kept;"),
        ("extra.rs", "fn main() {}\nmod declared;"),
        (
            "src/main.rs",
            "mod args;\nfn main() {}\n#[cfg(test)]\nmod tests;",
        ),
        ("src/bin/one.rs", "mod inline {}\nfn main() {}"),
        ("src/bin/two/main.rs", "\nmod parts;\nfn main() {}"),
        ("src/bin/two/parts.rs", "mod inner;"),
        ("examples/show.rs", "mod shown;\nfn main() {}"),
        ("build.rs", "mod built;\nfn main() {}"),
    ];
    let expected = [
        ("extra.rs", 2),
        ("src/bin/one.rs", 1),
        ("src/bin/two/main.rs", 2),
        ("src/main.rs", 1),
        ("src/main.rs", 4),
    ];
    assert_eq!(
        reported(&files),
        expected.map(|(path, line)| (path.to_string(), Some(line)))
    );
}

#[test]
fn programs_cargo_does_not_discover_are_not_roots() {
    let manifest = "[package]\nname = \"tool\"\nautobins = false\n[[bin]]\nname = \"named\"\n";
    let files = [
        ("Cargo.toml", manifest),
        ("src/lib.rs", ""),
        ("src/bin/named.rs", "mod declared;\nfn main() {}"),
        ("src/bin/other.rs", "mod ignored;\nfn main() {}"),
    ];
    assert_eq!(reported(&files), [("src/bin/named.rs".into(), Some(1))]);
}
