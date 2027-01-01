use super::coverage::{Case, MANIFEST, PYTHON, RUST, UNSELECTED, verify};
use crate::tests::{REPAIR, invoke, project, write};

const FORMS: [(&str, &str); 7] = [
    ("Cargo.toml", MANIFEST),
    (
        "src/lib.rs",
        "mod awaited;\nmod cases;\nmod drawn;\nmod known;\nmod quoted;\n",
    ),
    ("src/awaited.rs", "#[tokio::test]\nasync fn waits() {}\n"),
    ("src/cases.rs", "#[rstest]\nfn holds() {}\n"),
    (
        "src/drawn.rs",
        "proptest! {\n    #[test]\n    fn adds(value in 0..9) {}\n}\n",
    ),
    ("src/known.rs", "#[test]\nfn runs() {}\n"),
    ("src/quoted.rs", "pub const MARK: &str = \"#[test]\";\n"),
];
const ROOTED: [(&str, &str); 3] = [
    ("Cargo.toml", MANIFEST),
    ("src/lib.rs", "mod known;\n\n#[test]\nfn rooted() {}\n"),
    ("src/known.rs", "#[test]\nfn runs() {}\n"),
];
const SUFFIXED: [(&str, &str); 2] = [
    ("tests/form_test.py", "def test_form() -> None:\n    pass\n"),
    ("tests/test_b.py", "def test_b() -> None:\n    pass\n"),
];
const PARTED: [(&str, &str); 4] = [
    ("Cargo.toml", MANIFEST),
    ("src/lib.rs", "mod known;\n"),
    (
        "src/known.rs",
        "mod deep {\n    #[test]\n    fn runs() {}\n    #[test]\n    fn stays() {}\n}\n",
    ),
    (
        "tests/flow.rs",
        "mod outer {\n    #[test]\n    fn flows() {}\n}\n",
    ),
];
const LAZY: &str = "mod known;\npub fn run() { #[path = \"low.rs\"] mod low; low::go(); }\n";
const UNREAD: [(&str, &str); 5] = [
    ("Cargo.toml", MANIFEST),
    ("src/lib.rs", LAZY),
    ("src/low.rs", "pub fn go() {}\n#[test]\nfn runs() {}\n"),
    ("src/known.rs", "#[test]\nfn runs() {}\n"),
    ("tests/whole.rs", "#[test]\nfn runs() {}\n"),
];
const MINIMAL: Case = Case {
    groups: &[(&["src/lib.rs", "src/known.rs"], &["known::"])],
    ..RUST
};
const APART: [(&str, &str); 6] = [
    ("Cargo.toml", MANIFEST),
    ("src/lib.rs", LAZY),
    ("src/low.rs", "pub fn go() {}\n"),
    ("src/known.rs", "#[test]\nfn runs() {}\n"),
    ("fuzz/Cargo.toml", MANIFEST),
    ("fuzz/src/lib.rs", "#[test]\nfn runs() {}\n"),
];
const SHARED: [(&str, &str); 4] = [
    ("one/Cargo.toml", MANIFEST),
    (
        "one/src/lib.rs",
        "mod known;\n#[path = \"../../shared/both.rs\"]\nmod both;\n",
    ),
    ("one/src/known.rs", "#[test]\nfn runs() {}\n"),
    ("shared/both.rs", "#[test]\nfn runs() {}\n"),
];
const BUILT: [(&str, &str); 4] = [
    ("Cargo.toml", MANIFEST),
    (
        "src/lib.rs",
        "mod known;\ninclude!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/part.rs\"));\n",
    ),
    ("src/known.rs", "#[test]\nfn runs() {}\n"),
    ("src/part.rs", "#[test]\nfn joins() {}\n"),
];
const ABSENT: [(&str, &str); 4] = [
    ("Cargo.toml", MANIFEST),
    ("src/lib.rs", "mod known;\ninclude!(\"gone.rs\");\n"),
    ("src/known.rs", "#[test]\nfn runs() {}\n"),
    ("src/part.rs", "#[test]\nfn joins() {}\n"),
];
const NAMED_BY_A_KEYWORD: [(&str, &str); 3] = [
    ("Cargo.toml", MANIFEST),
    ("src/lib.rs", "mod r#type;\n"),
    ("src/type.rs", "#[test]\nfn runs() {}\n"),
];
const RECOGNIZED: [(&[(&str, &str)], Case); 14] = [
    (&UNREAD, MINIMAL),
    (
        &APART,
        Case {
            groups: &[(&["**"], &["known::"])],
            ..RUST
        },
    ),
    (
        &SHARED,
        Case {
            argv: &[
                "cargo",
                "test",
                "--manifest-path",
                "one/Cargo.toml",
                "--lib",
                "--",
            ],
            groups: &[(&["**"], &["known::", "both::"])],
            ..RUST
        },
    ),
    (
        &BUILT,
        Case {
            groups: &[(&["**"], &["known::"])],
            findings: &[(
                "src/part.rs",
                "the reading is incomplete at src/lib.rs:2: Rust source include needs a literal path",
            )],
            ..RUST
        },
    ),
    (
        &ABSENT,
        Case {
            groups: &[(&["**"], &["known::"])],
            findings: &[(
                "src/part.rs",
                "the reading is incomplete at src/lib.rs:2: included Rust source is absent",
            )],
            ..RUST
        },
    ),
    (
        &UNREAD,
        Case {
            groups: &[(&["**"], &["known::"])],
            findings: &[(
                "src/low.rs",
                "the reading is incomplete at src/lib.rs:2: file of a Rust module",
            )],
            ..RUST
        },
    ),
    (
        &UNREAD,
        Case {
            groups: &[(&["**"], &["::"])],
            ..RUST
        },
    ),
    (
        &NAMED_BY_A_KEYWORD,
        Case {
            groups: &[(&["**"], &["r#type::"])],
            ..RUST
        },
    ),
    (
        &PARTED,
        Case {
            groups: &[(&["src/**"], &["known::deep::runs"])],
            findings: &[(
                "src/known.rs",
                "targets deep::stays, so the gate never selects it",
            )],
            ..RUST
        },
    ),
    (
        &PARTED,
        Case {
            groups: &[(&["src/**"], &["deep::"]), (&["tests/**"], &["outer::"])],
            ..RUST
        },
    ),
    (
        &FORMS,
        Case {
            groups: &[(&["src/**"], &["known::"])],
            findings: &[
                ("src/awaited.rs", UNSELECTED),
                ("src/cases.rs", UNSELECTED),
                ("src/drawn.rs", "targets adds, so the gate never selects it"),
            ],
            ..RUST
        },
    ),
    (
        &ROOTED,
        Case {
            groups: &[(&["src/**"], &["known::"])],
            findings: &[("src/lib.rs", UNSELECTED)],
            ..RUST
        },
    ),
    (
        &ROOTED,
        Case {
            groups: &[(&["src/**"], &["known::", "rooted"])],
            ..RUST
        },
    ),
    (
        &SUFFIXED,
        Case {
            groups: &[(&["**"], &["tests/test_b.py"])],
            findings: &[("tests/form_test.py", UNSELECTED)],
            ..PYTHON
        },
    ),
];

#[test]
fn config_check_recognizes_each_form_of_a_test_and_no_text_that_only_names_one() {
    for (index, (sources, case)) in RECOGNIZED.iter().enumerate() {
        verify(&format!("form {index}"), sources, case);
    }
}

#[test]
fn a_crate_that_the_analysis_cannot_finish_is_an_error_of_the_check() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let commands = "test:\n  argv: [cargo, test, --lib, --]\n  accepts_args: true\n";
    let checks = format!(
        "- id: tests\n  kind: command\n  command: test\n  skill: {REPAIR}\n  \
         affected: [{{include: ['**'], targets: ['known::']}}]\n"
    );
    project(&root, commands, &checks);
    let links = (0..130).map(|link| {
        let next = link + 1;
        format!("pub mod m{link} {{ pub use super::m{next}::*; }}\n")
    });
    let source = String::from_iter(links) + "pub mod m130 { pub fn go() {} }\nmod known;\n";
    write(&root, "Cargo.toml", MANIFEST);
    write(&root, "src/lib.rs", &source);
    write(&root, "src/known.rs", "#[test]\nfn runs() {}\n");
    let result = invoke(&root, &["config-check"]);
    assert_eq!(result.code, Some(2), "{}", result.output());
    let named = result.stderr.contains("infinite recursion in glob imports");
    assert!(named, "{}", result.stderr);
}
