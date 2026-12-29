use super::coverage::{Case, RUST, UNSELECTED, verify};
use crate::tests::{REPAIR, invoke, project, write};
use std::fs;

type Finding = (&'static str, &'static str);

struct Joined {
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
const MAKES: &str = "#[macro_export] macro_rules! make { () => { mod low; } }\n";
const BOTH: &str = "[workspace]\nmembers = [\"one\", \"two\"]\n";
const LAZY: &str = "mod known;\npub fn run() { #[path = \"low.rs\"] mod low; low::go(); }\n";
const FAR: &str =
    "mod known;\npub fn run() { #[path = \"../../far/low.rs\"] mod low; low::go(); }\n";
const UNREAD: &str = "the reading is incomplete at two/src/lib.rs:2: file of a Rust module";
const PLAIN: Joined = Joined {
    top: BOTH,
    one: "",
    two: "",
    library: "mod known;\nmod low;\n",
    low: "two/src/low.rs",
    findings: &[("two/src/low.rs", UNSELECTED)],
};
const JOINED: [Joined; 9] = [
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
    for joined in &JOINED {
        let [one, two] = [ONE.to_owned() + joined.one, TWO.to_owned() + joined.two];
        let sources = [
            ("Cargo.toml", joined.top),
            ("src/lib.rs", ""),
            ("one/Cargo.toml", &one),
            ("one/src/lib.rs", MAKES),
            ("two/Cargo.toml", &two),
            ("two/src/lib.rs", joined.library),
            ("two/src/known.rs", RUNS),
            (joined.low, LOW),
        ];
        let case = Case {
            argv: &["cargo", "test", "--workspace", "--lib", "--"],
            groups: &[(&["**"], &["known::"])],
            findings: joined.findings,
            ..RUST
        };
        verify(joined.top, &sources, &case);
    }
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
