use crate::tests::{REPAIR, invoke, project, write};

type Group = (&'static [&'static str], &'static [&'static str]);

struct Case {
    argv: &'static [&'static str],
    groups: &'static [Group],
    findings: &'static [(&'static str, &'static str)],
    cwd: &'static str,
    include: &'static [&'static str],
}

const CARGO: &[&str] = &["cargo", "test", "--lib", "--"];
const PYTEST: &[&str] = &["uv", "run", "pytest"];
const MAKE: &[&str] = &["make", "check"];
const SILENT_RUST: &str = "map it to '::' (every test)";
const SILENT_PYTHON: &str = "map it to '.' (every test)";
const UNSELECTED: &str = "the gate never selects it";
const DEAD: (&str, &str) = (".agentrig/checks.yaml", "matches no test module");
const RUST: Case = Case {
    argv: CARGO,
    groups: &[],
    findings: &[],
    cwd: ".",
    include: &["**"],
};
const PYTHON: Case = Case {
    argv: PYTEST,
    ..RUST
};
const CASES: [(&str, Case); 16] = [
    (
        "rust-covered",
        Case {
            groups: &[(&["src/**"], &["core::"])],
            ..RUST
        },
    ),
    (
        "rust-named-test",
        Case {
            groups: &[(&["src/**"], &["core::mesh_tests::mesh"])],
            ..RUST
        },
    ),
    (
        "rust-unmatched-runs-everything",
        Case {
            groups: &[(&["src/core/**"], &["core::"])],
            ..RUST
        },
    ),
    (
        "rust-silent-source",
        Case {
            groups: &[(&["**"], &[]), (&["src/core/**"], &["core::"])],
            findings: &[("src/lib.rs", SILENT_RUST)],
            ..RUST
        },
    ),
    (
        "rust-unselected-test",
        Case {
            groups: &[(&["src/**"], &["core::other::"])],
            findings: &[("src/core/mesh_tests.rs", UNSELECTED), DEAD],
            ..RUST
        },
    ),
    (
        "rust-test-outside-check-include",
        Case {
            groups: &[(&["src/**"], &["core::other::"])],
            findings: &[DEAD],
            include: &["src/lib.rs"],
            ..RUST
        },
    ),
    (
        "rust-unselected-test-inside-check-include",
        Case {
            groups: &[(&["src/**"], &["core::other::"])],
            findings: &[("src/core/mesh_tests.rs", UNSELECTED), DEAD],
            include: &["src/core/**"],
            ..RUST
        },
    ),
    (
        "python-covered",
        Case {
            groups: &[(&["**"], &["tests"])],
            ..PYTHON
        },
    ),
    (
        "python-nodes",
        Case {
            groups: &[(
                &["**"],
                &["tests/unit/test_a.py::test_a", "tests/test_b.py"],
            )],
            ..PYTHON
        },
    ),
    (
        "python-command-directory",
        Case {
            groups: &[(&["**"], &["unit", "test_b.py"])],
            cwd: "tests",
            ..PYTHON
        },
    ),
    (
        "python-silent-source",
        Case {
            groups: &[(&["src/**"], &[]), (&["tests/**"], &["tests"])],
            findings: &[("src/app.py", SILENT_PYTHON)],
            ..PYTHON
        },
    ),
    (
        "python-silent-source-outside-check-include",
        Case {
            groups: &[(&["src/**"], &[]), (&["tests/**"], &["tests"])],
            include: &["tests/**"],
            ..PYTHON
        },
    ),
    (
        "python-sibling-unselected",
        Case {
            groups: &[(&["**"], &["tests/test_b.py"])],
            findings: &[("tests/unit/test_a.py", UNSELECTED)],
            ..PYTHON
        },
    ),
    (
        "python-selected-only-by-changes-of-another-group",
        Case {
            groups: &[
                (&["tests/unit/**"], &["tests/test_b.py"]),
                (&["tests/test_b.py"], &["tests"]),
            ],
            findings: &[("tests/unit/test_a.py", UNSELECTED)],
            ..PYTHON
        },
    ),
    (
        "python-dead-target",
        Case {
            groups: &[(&["**"], &["tests", "moved"])],
            findings: &[DEAD],
            ..PYTHON
        },
    ),
    (
        "unknown-runner-unchecked",
        Case {
            argv: MAKE,
            groups: &[(&["**"], &[])],
            ..RUST
        },
    ),
];
const MANIFEST: &str = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n";
const SOURCES: [(&str, &str); 7] = [
    ("Cargo.toml", MANIFEST),
    ("src/lib.rs", "pub mod core;\n"),
    ("src/core/mod.rs", "mod mesh_tests;\n"),
    ("src/core/mesh_tests.rs", "#[test]\nfn mesh() {}\n"),
    ("src/app.py", "VALUE = 1\n"),
    ("tests/test_b.py", "def test_b() -> None:\n    pass\n"),
    ("tests/unit/test_a.py", "def test_a() -> None:\n    pass\n"),
];
const TESTS: &str = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn runs() {}\n}\n";
const GAME: &str = "native/host/game.rs";
const THING: &str = "native/host/parts/thing.rs";
const MOUNTED_MANIFEST: &str =
    "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\n[lib]\npath = \"core/lib.rs\"\n";
const NATIVE: &str = "mod host;\n\npub fn size() -> usize {\n    mod local {\n        pub const SIZE: usize = 1;\n    }\n    local::SIZE\n}\n";
const MOUNTED: [(&str, &str); 7] = [
    ("Cargo.toml", MOUNTED_MANIFEST),
    (
        "core/lib.rs",
        "#[path = \"../native/mod.rs\"]\npub mod native;\n",
    ),
    ("native/main.rs", "fn main() {}\n"),
    ("native/mod.rs", NATIVE),
    (
        "native/host/mod.rs",
        "mod game;\n#[path = \"parts/thing.rs\"]\nmod widget;\n",
    ),
    (GAME, TESTS),
    (THING, TESTS),
];
const MODULE_TREE: [Case; 4] = [
    Case {
        groups: &[(
            &["**"],
            &[
                "native::host::game::tests::",
                "native::host::widget::tests::",
            ],
        )],
        ..RUST
    },
    Case {
        groups: &[(&["**"], &["game::tests::", "widget::"])],
        ..RUST
    },
    Case {
        groups: &[(&["**"], &["game::tests::", "host::parts::thing::tests::"])],
        findings: &[(THING, UNSELECTED)],
        ..RUST
    },
    Case {
        groups: &[(&["**"], &["host::world::tests::"])],
        findings: &[(GAME, UNSELECTED), (THING, UNSELECTED), DEAD],
        ..RUST
    },
];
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
const NAMED_BY_A_KEYWORD: [(&str, &str); 3] = [
    ("Cargo.toml", MANIFEST),
    ("src/lib.rs", "mod r#type;\n"),
    ("src/type.rs", "#[test]\nfn runs() {}\n"),
];
const RECOGNIZED: [(&[(&str, &str)], Case); 9] = [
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
const NOTHING: Option<&str> = Some("include entry 'future/**' selects nothing in the project");
const OUTDATED: Option<&str> = Some("include entry 'src/**' is listed under `empty` but selects");
const ENTRIES: [(&str, Option<&str>); 6] = [
    ("  include: ['src/**', 'future/**']\n", NOTHING),
    (
        "  include: ['src/**', 'future/**']\n  empty: ['future/**']\n",
        None,
    ),
    ("  include: ['src/**']\n  empty: ['src/**']\n", OUTDATED),
    (
        "  affected: [{include: ['future/**'], targets: []}]\n",
        NOTHING,
    ),
    (
        "  affected: [{include: ['future/**'], empty: ['future/**'], targets: []}]\n",
        None,
    ),
    (
        "  affected: [{include: ['src/**'], empty: ['src/**'], targets: []}]\n",
        OUTDATED,
    ),
];

fn list(items: &[&str]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| format!("'{item}'")).collect();
    format!("[{}]", quoted.join(", "))
}

fn verify(name: &str, sources: &[(&str, &str)], case: &Case) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let (argv, cwd) = (list(case.argv), case.cwd);
    let commands = format!("test:\n  argv: {argv}\n  accepts_args: true\n  cwd: '{cwd}'\n");
    let group = |(include, targets): &Group| {
        format!("{{include: {}, targets: {}}}", list(include), list(targets))
    };
    let groups: Vec<String> = case.groups.iter().map(group).collect();
    let checks = format!(
        "- id: tests\n  kind: command\n  command: test\n  include: {}\n  skill: {REPAIR}\n  affected: [{}]\n",
        list(case.include),
        groups.join(", ")
    );
    project(&root, &commands, &checks);
    for (path, text) in sources {
        write(&root, path, text);
    }
    let result = invoke(&root, &["config-check"]);
    let findings = case.findings;
    let code = i32::from(!findings.is_empty());
    assert_eq!(result.code, Some(code), "{name}: {}", result.output());
    let reported = result.stderr.matches("ERROR [tests]").count();
    assert_eq!(reported, findings.len(), "{name}: {}", result.stderr);
    for (path, fragment) in findings {
        let start = format!("ERROR [tests] {path}: ");
        let line = result.stderr.split_once(&start).unwrap().1.lines().next();
        let line = line.unwrap();
        assert!(line.contains(fragment), "{name}: {line}");
        assert!(line.contains(REPAIR), "{name}: {line}");
        let rerun = line.split_once("RERUN: ").unwrap().1;
        assert!(rerun.contains("config-check"), "{name}: {line}");
    }
    let valid = result.stdout.contains("Scaffold configuration is valid");
    assert_eq!(valid, findings.is_empty(), "{name}: {}", result.output());
    let unchecked = result.stdout.contains("UNCHECKED [tests]: ");
    assert_eq!(unchecked, case.argv == MAKE, "{name}: {}", result.stdout);
}

#[test]
fn config_check_reports_paths_the_affected_map_leaves_untested() {
    for (name, case) in &CASES {
        verify(name, &SOURCES, case);
    }
}

#[test]
fn config_check_recognizes_each_form_of_a_test_and_no_text_that_only_names_one() {
    for (index, (sources, case)) in RECOGNIZED.iter().enumerate() {
        verify(&format!("form {index}"), sources, case);
    }
}

#[test]
fn config_check_refuses_a_check_entry_that_selects_nothing_unless_marked() {
    for (lists, refusal) in ENTRIES {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let commands = "test:\n  argv: [make, check]\n  accepts_args: true\n";
        let check = format!("- id: tests\n  kind: command\n  command: test\n  skill: {REPAIR}\n");
        project(&root, commands, &(check + lists));
        write(&root, "src/app.py", "VALUE = 1\n");
        let result = invoke(&root, &["config-check"]);
        let code = i32::from(refusal.is_some());
        assert_eq!(result.code, Some(code), "{lists}: {}", result.output());
        let named = refusal.is_none_or(|refusal| result.stderr.contains(refusal));
        assert!(named, "{lists}: {}", result.stderr);
    }
}

#[test]
fn cargo_targets_follow_the_declared_module_tree() {
    for (index, case) in MODULE_TREE.iter().enumerate() {
        verify(&format!("module tree {index}"), &MOUNTED, case);
    }
}
