use super::coverage::{Case, RUST, UNSELECTED, verify};
use crate::tests::{REPAIR, invoke, project, write};
use std::fs;

type Finding = (&'static str, &'static str);

struct Joined {
    argv: &'static [&'static str],
    top: &'static str,
    one: &'static str,
    two: &'static str,
    library: &'static str,
    low: &'static str,
    findings: &'static [Finding],
}

const ONE: &str = "[package]\nname = \"one\"\nversion = \"0.1.0\"\n";
const TWO: &str = "[package]\nname = \"two\"\nversion = \"0.1.0\"\n";
const RUNS: &str = "#[test]\nfn runs() {}\n";
const LOW: &str = "pub fn go() {}\n#[test]\nfn stays() {}\n";
const MAKES: &str = "mod known;\n#[macro_export] macro_rules! make { () => { mod low; } }\n";
const BOTH: &str = "[workspace]\nmembers = [\"one\", \"two\"]\n";
const LAZY: &str = "mod known;\npub fn run() { #[path = \"low.rs\"] mod low; low::go(); }\n";
const FAR: &str =
    "mod known;\npub fn run() { #[path = \"../../far/low.rs\"] mod low; low::go(); }\n";
const UNREAD: &str = "the reading is incomplete at two/src/lib.rs:2: file of a Rust module";
const UNREAD_FAR: &str = "the reading is incomplete at one/src/shared.rs:1: file of a Rust module";
const WHOLE: &[&str] = &["cargo", "test", "--workspace", "--lib", "--"];
const PLAIN: Joined = Joined {
    argv: WHOLE,
    top: BOTH,
    one: "",
    two: "",
    library: "mod known;\nmod low;\n",
    low: "two/src/low.rs",
    findings: &[("two/src/low.rs", UNSELECTED)],
};
const NAMED: [Joined; 31] = [
    Joined {
        top: "[workspace]\nmembers = [\"one\", \"one/../two\"]\nexclude = [\"two\"]\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path",
            "one/Cargo.toml",
            "--workspace",
            "--lib",
            "--",
        ],
        top: "[workspace]\nmembers = [\"two\"]\nexclude = [\"one\"]\n",
        one: "[workspace]\n[dependencies]\ntwo = {path = \"../two\"}\n",
        two: "workspace = \"..\"\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: LIB,
        top: "[workspace]\nmembers = [\"one\", \"two\"]\ndefault-members = [\"one\"]\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path",
            "one/Cargo.toml",
            "--lib",
            "--",
        ],
        top: "[workspace]\nmembers = [\"one\", \"two\"]\ndefault-members = [\"two\"]\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "-p",
            "path+file:///far/any#two@0.1.0",
            "--lib",
            "--",
        ],
        ..PLAIN
    },
    Joined {
        argv: &["cargo", "test", "-p", "one", "--lib", "--", "--workspace"],
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &["cargo", "test", "-qp", "one", "--lib", "--"],
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &["cargo", "test", "-vpone", "--lib", "--"],
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &["cargo", "test", "-vqp=two", "--lib", "--"],
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "-p",
            "path+file:///far/one#0.1.0",
            "--lib",
            "--",
        ],
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &["cargo", "test", "-p", "[to]*", "--lib", "--"],
        top: "[workspace]\nmembers = [\"one\"]\nexclude = [\"two\"]\n",
        one: "[dependencies]\ntwo = {path = \"../two\"}\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path",
            "one/Cargo.toml",
            "--workspace",
            "--lib",
            "--",
        ],
        top: "",
        one: "[workspace]\nexclude = [\".\"]\n[dependencies]\ntwo = {path = \"../two\"}\n",
        two: "workspace = \"../one\"\n",
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path",
            "one/Cargo.toml",
            "-p",
            "two",
            "--lib",
            "--",
        ],
        top: "[package]\nname = \"top\"\nversion = \"0.1.0\"\n[workspace]\nexclude = [\"one\"]\n[workspace.dependencies]\ntwo = {path = \"two\"}\n[dependencies]\ntwo = {workspace = true}\n",
        one: "[workspace]\n[dependencies]\ntop = {path = \"..\"}\n",
        ..PLAIN
    },
    Joined {
        argv: &["cargo", "test", "-p", "one", "--lib", "--"],
        library: LAZY,
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &["cargo", "test", "-p", "two", "--lib", "--"],
        top: "[workspace]\nmembers = [\"one\"]\nexclude = [\"two\"]\n",
        one: "[dependencies]\ntwo = {path = \"../two\"}\n",
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path",
            "one/Cargo.toml",
            "--workspace",
            "--lib",
            "--",
        ],
        top: "",
        one: "workspace = \"../two\"\n",
        two: "[workspace]\nmembers = [\"../one\"]\n",
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path",
            "one/Cargo.toml",
            "--workspace",
            "--lib",
            "--",
        ],
        top: "[workspace]\nmembers = [\"two\"]\nexclude = [\"one\"]\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path",
            "one/Cargo.toml",
            "--workspace",
            "--lib",
            "--",
        ],
        top: "",
        one: "[workspace]\n[dependencies]\ntwo = {path = \"../two\"}\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        top: "[workspace]\nmembers = [\"one\", \"two\"]\nexclude = [\"two\"]\n",
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path",
            "one/Cargo.toml",
            "--workspace",
            "--lib",
            "--",
        ],
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path=one/Cargo.toml",
            "--lib",
            "--",
        ],
        findings: &[],
        ..PLAIN
    },
    Joined {
        two: "autolib = false\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        two: "autolib = false\n[lib]\nname = \"two\"\n",
        ..PLAIN
    },
    Joined {
        argv: &[
            "cargo",
            "test",
            "--manifest-path",
            "two/Cargo.toml",
            "--lib",
            "--",
        ],
        top: "[workspace]\nexclude = [\"one\", \"two\"]\n",
        two: "[dependencies]\nother = {path = \"../one\", package = \"one\"}\n",
        library: "mod known;\nother::make!();\n",
        ..PLAIN
    },
    Joined {
        argv: LIB,
        top: "[package]\nname = \"top\"\nversion = \"0.1.0\"\n[workspace]\nmembers = [\"one\", \"two\"]\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: LIB,
        top: "[package]\nname = \"top\"\nversion = \"0.1.0\"\n[workspace]\nmembers = [\"one\", \"two\"]\ndefault-members = [\"t*\"]\n",
        ..PLAIN
    },
    Joined { argv: LIB, ..PLAIN },
    Joined {
        argv: &["cargo", "test", "-p", "one", "--lib", "--"],
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: &["cargo", "test", "--package=t*@0.1.0", "--lib", "--"],
        ..PLAIN
    },
    Joined {
        argv: &["cargo", "test", "--all", "--exclude", "two", "--lib", "--"],
        findings: &[],
        ..PLAIN
    },
    Joined {
        argv: LIB,
        top: "[package]\nname = \"top\"\nversion = \"0.1.0\"\n[dependencies]\ntwo = {path = \"two\"}\n",
        library: LAZY,
        low: "src/low.rs",
        findings: &[],
        ..PLAIN
    },
];
const LIB: &[&str] = &["cargo", "test", "--lib", "--"];
const JOINED: [Joined; 12] = [
    Joined {
        top: "[workspace]\nmembers = [\"one\"]\n",
        one: "[dev-dependencies]\ntwo = {path = \"../two\"}\n[dev_dependencies]\nabsent = \"1\"\n",
        ..PLAIN
    },
    Joined {
        top: "[workspace]\nmembers = [\"one\"]\n",
        one: "[dev_dependencies]\ntwo = {path = \"../two\"}\n",
        ..PLAIN
    },
    Joined {
        top: "[workspace]\nmembers = [\"one\"]\n",
        one: "[build_dependencies]\ntwo = {path = \"../two\"}\n",
        ..PLAIN
    },
    Joined {
        top: "[workspace]\nmembers = [\"./two\"]\n",
        library: LAZY,
        findings: &[("two/src/low.rs", UNREAD)],
        ..PLAIN
    },
    Joined {
        library: FAR,
        low: "far/low.rs",
        findings: &[("far/low.rs", UNREAD)],
        ..PLAIN
    },
    Joined {
        top: "[package]\nname = \"top\"\nversion = \"0.1.0\"\n[workspace]\n[dependencies]\ntwo = {path = \"two\"}\n",
        ..PLAIN
    },
    Joined {
        top: "[workspace]\nmembers = [\"one\"]\n",
        one: "[dev-dependencies]\nother = {path = \"../two\", package = \"two\"}\n",
        ..PLAIN
    },
    Joined {
        top: "[workspace]\nmembers = [\"one\"]\nexclude = [\"two\"]\n",
        one: "[dependencies]\ntwo = {path = \"../two\"}\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        top: "[package]\nname = \"top\"\nversion = \"0.1.0\"\n[dependencies]\ntwo = {path = \"two\"}\n",
        findings: &[],
        ..PLAIN
    },
    Joined {
        one: "[lib]\nname = \"own\"\n",
        two: "[dependencies]\none = {path = \"../one\"}\n",
        library: "mod known;\nown::make!();\n",
        ..PLAIN
    },
    Joined {
        two: "[dependencies]\nother-one = {path = \"../one\", package = \"one\"}\n",
        library: "mod known;\nother_one::make!();\n",
        ..PLAIN
    },
    Joined {
        top: "[workspace]\nmembers = [\"one\", \"two\"]\n[workspace.dependencies]\nother = {path = \"one\", package = \"one\"}\n",
        two: "[dependencies]\nother = {workspace = true}\n",
        library: "mod known;\nother::make!();\n",
        ..PLAIN
    },
];

#[test]
fn config_check_reads_the_packages_of_a_workspace_as_cargo_joins_and_names_them() {
    each(&JOINED);
}

#[test]
fn config_check_reads_the_packages_whose_tests_the_command_runs() {
    each(&NAMED);
}

fn each(cases: &[Joined]) {
    for joined in cases {
        let [one, two] = [ONE.to_owned() + joined.one, TWO.to_owned() + joined.two];
        let is_a_package = joined.top.contains("[package]");
        let own = if is_a_package { RUNS } else { "" };
        let sources = [
            ("Cargo.toml", joined.top),
            ("src/lib.rs", "mod known;\n"),
            ("src/known.rs", own),
            ("one/Cargo.toml", &one),
            ("one/src/lib.rs", MAKES),
            ("one/src/known.rs", RUNS),
            ("two/Cargo.toml", &two),
            ("two/src/lib.rs", joined.library),
            ("two/src/known.rs", RUNS),
            (joined.low, LOW),
        ];
        let case = Case {
            argv: joined.argv,
            groups: &[(&["**"], &["known::"])],
            findings: joined.findings,
            ..RUST
        };
        let name = format!("{:?} {}{}", joined.argv, joined.top, joined.two);
        verify(&name, &sources, &case);
    }
}

const OPEN: &str = "pub mod shared;\nmod other;\n";
const HIDING: &str = "pub mod shared;\nmod other;\npub fn run() { mod low; low::go(); }\n";
const APART: [(&str, &str, &str, &[Finding]); 5] = [
    (
        OPEN,
        "low.rs",
        "one/src/low.rs",
        &[("one/src/low.rs", UNREAD_FAR)],
    ),
    (
        OPEN,
        "../../two/src/low.rs",
        "two/src/low.rs",
        &[("two/src/low.rs", UNREAD_FAR)],
    ),
    (
        OPEN,
        "../../far/low.rs",
        "far/low.rs",
        &[("far/low.rs", UNREAD_FAR)],
    ),
    (OPEN, "low.rs", "one/src/other.rs", &[]),
    (HIDING, "other.rs", "one/src/run/low.rs", &[]),
];

#[test]
fn config_check_tells_an_unread_place_that_a_tested_crate_reads_in_another_package() {
    for (library, path, low, findings) in APART {
        let shared = format!("pub fn run() {{ #[path = \"{path}\"] mod low; low::go(); }}\n");
        let sources = [
            ("Cargo.toml", BOTH),
            ("one/Cargo.toml", ONE),
            ("one/src/lib.rs", library),
            ("one/src/other.rs", RUNS),
            ("one/src/shared.rs", &shared),
            ("two/Cargo.toml", TWO),
            (
                "two/src/lib.rs",
                "mod known;\n#[path = \"../../one/src/shared.rs\"] pub mod shared;\n",
            ),
            ("two/src/known.rs", RUNS),
            (low, LOW),
        ];
        let case = Case {
            argv: &["cargo", "test", "-p", "two", "--lib", "--"],
            groups: &[(&["**"], &["known::"])],
            findings,
            ..RUST
        };
        verify(low, &sources, &case);
    }
}

#[test]
fn config_check_looks_for_the_manifest_above_the_folder_of_the_command() {
    let sources = [
        ("one/Cargo.toml", ONE),
        ("one/src/lib.rs", "mod known;\nmod low;\n"),
        ("one/src/known.rs", RUNS),
        ("one/src/low.rs", LOW),
    ];
    let case = Case {
        groups: &[(&["**"], &["known::"])],
        findings: &[("one/src/low.rs", UNSELECTED)],
        cwd: "one/src",
        ..RUST
    };
    verify("one/src", &sources, &case);
}

#[test]
fn config_check_passes_a_rust_file_that_is_no_text() {
    for path in ["samples/latin.rs", "one/samples/latin.rs"] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let commands = "test:\n  argv: [cargo, test, --manifest-path, one/Cargo.toml, --lib, --]\n  accepts_args: true\n";
        let checks = format!(
            "- id: tests\n  kind: command\n  command: test\n  skill: {REPAIR}\n  \
             affected: [{{include: ['**'], targets: ['known::']}}]\n"
        );
        project(&root, commands, &checks);
        write(&root, "one/Cargo.toml", ONE);
        write(&root, "one/src/lib.rs", "mod known;\n");
        write(&root, "one/src/known.rs", RUNS);
        write(&root, path, "");
        fs::write(root.join(path), b"// \xe9\npub fn go() {}\n").unwrap();
        let result = invoke(&root, &["config-check"]);
        assert_eq!(result.code, Some(0), "{path}: {}", result.output());
    }
}
