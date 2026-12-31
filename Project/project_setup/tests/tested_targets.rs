use super::coverage::{Case, RUST, UNSELECTED, verify};

type Finding = (&'static str, &'static str);
type Flags = &'static [&'static str];

const PACKAGE: &str = "[package]\nname = \"top\"\nversion = \"0.1.0\"\n";
const RUNS: &str = "#[test]\nfn runs() {}\n";
const PROCEDURE: &str =
    "[package]\nname = \"mac\"\nversion = \"0.1.0\"\n[lib]\nproc-macro = true\n";
const PASS: &str = "#[proc_macro]\npub fn pass(input: proc_macro::TokenStream) -> proc_macro::TokenStream { input }\n";
const LIBRARY: Finding = ("parts/library.rs", UNSELECTED);
const MAIN: Finding = ("parts/main.rs", UNSELECTED);
const TOOL: Finding = ("parts/tool.rs", UNSELECTED);
const EXAMPLE: Finding = ("parts/example.rs", UNSELECTED);
const TEST: Finding = ("parts/test.rs", UNSELECTED);
const DEEP: Finding = ("parts/deep.rs", UNSELECTED);
const BENCH: Finding = ("parts/bench.rs", UNSELECTED);
const TARGETS: [(&str, &str); 17] = [
    (
        "src/lib.rs",
        "mod known;\n#[path = \"../parts/library.rs\"] mod part;\n",
    ),
    ("src/known.rs", RUNS),
    (
        "src/main.rs",
        "#[path = \"../parts/main.rs\"] mod part;\nfn main() {}\n",
    ),
    (
        "src/bin/tool.rs",
        "#[path = \"../../parts/tool.rs\"] mod part;\nfn main() {}\n",
    ),
    (
        "examples/show.rs",
        "#[path = \"../parts/example.rs\"] mod part;\nfn main() {}\n",
    ),
    ("tests/it.rs", "#[path = \"../parts/test.rs\"] mod part;\n"),
    (
        "tests/deep/main.rs",
        "#[path = \"../../parts/deep.rs\"] mod part;\n",
    ),
    (
        "benches/speed.rs",
        "#[path = \"../parts/bench.rs\"] mod part;\n",
    ),
    (
        "build.rs",
        "#[path = \"parts/build.rs\"] mod part;\nfn main() {}\n",
    ),
    ("parts/library.rs", RUNS),
    ("parts/main.rs", RUNS),
    ("parts/tool.rs", RUNS),
    ("parts/example.rs", RUNS),
    ("parts/test.rs", RUNS),
    ("parts/deep.rs", RUNS),
    ("parts/bench.rs", RUNS),
    ("parts/build.rs", RUNS),
];
const FLAGS: [(Flags, &[Finding]); 14] = [
    (&[], &[LIBRARY, MAIN, TOOL, TEST, DEEP]),
    (&["--lib"], &[LIBRARY]),
    (&["--bins"], &[MAIN, TOOL]),
    (&["--tests"], &[LIBRARY, MAIN, TOOL, TEST, DEEP]),
    (&["--benches"], &[LIBRARY, MAIN, TOOL, BENCH]),
    (&["--examples"], &[EXAMPLE]),
    (
        &["--all-targets"],
        &[LIBRARY, MAIN, TOOL, TEST, DEEP, BENCH, EXAMPLE],
    ),
    (&["--bin", "too*"], &[TOOL]),
    (&["--bin=top"], &[MAIN]),
    (&["--example", "show"], &[EXAMPLE]),
    (&["--bench", "speed"], &[BENCH]),
    (&["--test", "deep", "--lib"], &[LIBRARY, DEEP]),
    (&["--doc"], &[]),
    (&["--lib", "--", "--bins"], &[LIBRARY]),
];
const FIRST: [(&str, Flags, &[Finding]); 3] = [
    (
        "edition = \"2015\"\n[[bin]]\nname = \"tool\"\n",
        &[],
        &[LIBRARY, TOOL, TEST, DEEP],
    ),
    (
        "edition = \"2015\"\nautobins = true\n[[bin]]\nname = \"tool\"\n",
        &[],
        &[LIBRARY, MAIN, TOOL, TEST, DEEP],
    ),
    (
        "edition = \"2015\"\n[[test]]\nname = \"it\"\n",
        &[],
        &[LIBRARY, MAIN, TOOL, TEST],
    ),
];
const SWITCHED: [(&str, Flags, &[Finding]); 12] = [
    ("[lib]\ntest = false\n", &[], &[MAIN, TOOL, TEST, DEEP]),
    ("[lib]\ntest = false\n", &["--lib"], &[LIBRARY]),
    (
        "[lib]\nbench = false\n",
        &["--benches"],
        &[MAIN, TOOL, BENCH],
    ),
    (
        "[[bin]]\nname = \"tool\"\ntest = false\n",
        &[],
        &[LIBRARY, MAIN, TEST, DEEP],
    ),
    (
        "[[bin]]\nname = \"tool\"\npath = \"src/main.rs\"\n",
        &[],
        &[LIBRARY, MAIN, TEST, DEEP],
    ),
    (
        "[[bin]]\nname = \"top\"\ntest = false\n",
        &[],
        &[LIBRARY, TOOL, TEST, DEEP],
    ),
    (
        "[[bin]]\nname = \"other\"\npath = \"src/main.rs\"\ntest = false\n",
        &[],
        &[LIBRARY, TOOL, TEST, DEEP],
    ),
    (
        "[[example]]\nname = \"show\"\ntest = true\n",
        &["--tests"],
        &[LIBRARY, MAIN, TOOL, TEST, DEEP, EXAMPLE],
    ),
    (
        "[[test]]\nname = \"it\"\nharness = false\n",
        &["--tests"],
        &[LIBRARY, MAIN, TOOL, DEEP],
    ),
    ("autotests = false\n", &[], &[LIBRARY, MAIN, TOOL]),
    ("autobenches = false\n", &["--bench", "*"], &[]),
    ("autoexamples = false\n", &["--examples"], &[]),
];

fn check(settings: &str, flags: &[&'static str], findings: &'static [Finding]) {
    let argv = match flags.contains(&"--") {
        true => [&["cargo", "test"], flags].concat(),
        false => [&["cargo", "test"], flags, &["--"]].concat(),
    };
    let is_new = !settings.contains("edition");
    let edition = if is_new { "edition = \"2021\"\n" } else { "" };
    let manifest = PACKAGE.to_owned() + edition + settings;
    let mut sources = TARGETS.to_vec();
    sources.push(("Cargo.toml", &manifest));
    let case = Case {
        argv: argv.leak(),
        groups: &[(&["**"], &["known::"])],
        findings,
        ..RUST
    };
    verify(&format!("{flags:?} {settings}"), &sources, &case);
}

#[test]
fn config_check_reads_the_targets_whose_tests_the_flags_of_the_command_run() {
    for (flags, findings) in FLAGS {
        check("", flags, findings);
    }
}

#[test]
fn config_check_reads_the_targets_that_the_manifest_leaves_tested() {
    for (settings, flags, findings) in SWITCHED {
        check(settings, flags, findings);
    }
}

#[test]
fn config_check_finds_no_more_targets_beside_those_the_first_edition_lists() {
    for (settings, flags, findings) in FIRST {
        check(settings, flags, findings);
    }
}

struct Placed {
    settings: &'static str,
    flags: Flags,
    root: &'static str,
    beside: &'static str,
    findings: &'static [Finding],
}

const LOW: &[Finding] = &[("parts/low.rs", UNSELECTED)];
const PLACED: [Placed; 9] = [
    Placed {
        settings: "[[bin]]\nname = \"spare\"\n",
        flags: &[],
        root: "src/main.rs",
        beside: "src/lib.rs",
        findings: LOW,
    },
    Placed {
        settings: "[[bin]]\nname = \"tool\"\n",
        flags: &[],
        root: "src/tool.rs",
        beside: "tests/it.rs",
        findings: LOW,
    },
    Placed {
        settings: "[[bin]]\nname = \"tool\"\n",
        flags: &[],
        root: "src/main.rs",
        beside: "src/lib.rs",
        findings: LOW,
    },
    Placed {
        settings: "[[bin]]\nname = \"tool\"\n",
        flags: &[],
        root: "src/bin/main.rs",
        beside: "src/lib.rs",
        findings: LOW,
    },
    Placed {
        settings: "[[bin]]\nname = \"top\"\n",
        flags: &[],
        root: "src/main.rs",
        beside: "src/bin/top.rs",
        findings: LOW,
    },
    Placed {
        settings: "[lib]\nname = \"top\"\n",
        flags: &[],
        root: "src/top.rs",
        beside: "tests/it.rs",
        findings: LOW,
    },
    Placed {
        settings: "[[bench]]\nname = \"bench\"\n",
        flags: &["--benches"],
        root: "src/bench.rs",
        beside: "src/lib.rs",
        findings: LOW,
    },
    Placed {
        settings: "edition = \"2021\"\n[[bin]]\nname = \"tool\"\n",
        flags: &["--bin", "tool"],
        root: "src/bin/main.rs",
        beside: "src/bin/tool.rs",
        findings: &[],
    },
    Placed {
        settings: "",
        flags: &[],
        root: "tests/.low.rs",
        beside: "src/lib.rs",
        findings: &[],
    },
];

#[test]
fn config_check_finds_a_target_without_a_path_where_the_edition_places_it() {
    for Placed {
        settings,
        flags,
        root,
        beside,
        findings,
    } in PLACED
    {
        let above = "../".repeat(root.matches('/').count());
        let source = format!("#[path = \"{above}parts/low.rs\"] mod low;\nfn main() {{}}\n");
        let known = "../".repeat(beside.matches('/').count());
        let known = format!("#[path = \"{known}parts/known.rs\"] mod known;\nfn main() {{}}\n");
        let manifest = PACKAGE.to_owned() + settings;
        let sources = [
            ("Cargo.toml", manifest.as_str()),
            (root, &source),
            (beside, &known),
            ("src/spare.rs", ""),
            ("parts/low.rs", RUNS),
            ("parts/known.rs", RUNS),
        ];
        let case = Case {
            argv: [&["cargo", "test"], flags, &["--"]].concat().leak(),
            groups: &[(&["**"], &["known::"])],
            findings,
            ..RUST
        };
        verify(&format!("{root} {settings}"), &sources, &case);
    }
}

#[test]
fn config_check_leaves_a_manifest_that_does_not_parse_to_its_own_package() {
    let sources = [
        ("Cargo.toml", PACKAGE),
        (
            "src/lib.rs",
            "mod known;\npub fn run() { #[path = \"low.rs\"] mod low; low::go(); }\n",
        ),
        ("src/known.rs", RUNS),
        ("src/low.rs", "pub fn go() {}\n"),
        (
            "template/Cargo.toml",
            "[package]\nname = \"{{name}}\"\nversion = {{version}}\n",
        ),
        ("template/src/lib.rs", RUNS),
    ];
    let case = Case {
        groups: &[(&["**"], &["known::"])],
        ..RUST
    };
    verify("a template", &sources, &case);
}

#[test]
fn config_check_reads_a_package_whose_table_has_its_old_name() {
    let manifest = PACKAGE.replace("[package]", "[project]");
    let sources = [
        ("Cargo.toml", manifest.as_str()),
        ("src/lib.rs", "mod known;\nmod low;\n"),
        ("src/known.rs", RUNS),
        ("src/low.rs", RUNS),
    ];
    let case = Case {
        groups: &[(&["**"], &["known::"])],
        findings: &[("src/low.rs", UNSELECTED)],
        ..RUST
    };
    verify("a table project", &sources, &case);
}

#[test]
fn config_check_names_a_module_as_the_edition_of_its_package_prints_it() {
    let plain = "[workspace]\nmembers = [\"one\"]\n";
    let shared = plain.to_owned() + "[workspace.package]\nedition = \"2024\"\n";
    let raw: &[(&[&str], &[&str])] = &[(&["**"], &["inner::r#gen::"])];
    let bare: &[(&[&str], &[&str])] = &[(&["**"], &["inner::gen::"])];
    let editions = [
        ("edition = \"2024\"\n", plain, raw),
        ("edition = \"2021\"\n", plain, bare),
        ("", plain, bare),
        ("edition = {workspace = true}\n", shared.as_str(), raw),
    ];
    for (edition, top, groups) in editions {
        let manifest = PACKAGE.to_owned() + edition;
        let sources = [
            ("Cargo.toml", top),
            ("one/Cargo.toml", &manifest),
            ("one/src/lib.rs", "mod inner {\n    mod r#gen;\n}\n"),
            ("one/src/inner/gen.rs", RUNS),
        ];
        let case = Case { groups, ..RUST };
        verify(edition, &sources, &case);
    }
}

#[test]
fn config_check_follows_the_workspace_that_a_package_above_names() {
    let above = PACKAGE.to_owned() + "workspace = \"hub\"\n";
    let sources = [
        ("Cargo.toml", above.as_str()),
        ("src/lib.rs", "mod known;\nmod low;\n"),
        ("src/known.rs", RUNS),
        ("src/low.rs", RUNS),
        (
            "hub/Cargo.toml",
            "[workspace]\nmembers = [\"..\", \"../one\"]\n",
        ),
        (
            "one/Cargo.toml",
            "[package]\nname = \"one\"\nversion = \"0.1.0\"\n",
        ),
        ("one/src/lib.rs", "mod known;\n"),
        ("one/src/known.rs", RUNS),
    ];
    let case = Case {
        argv: &["cargo", "test", "--workspace", "--lib", "--"],
        groups: &[(&["**"], &["known::"])],
        findings: &[("src/low.rs", UNSELECTED)],
        cwd: "one",
        ..RUST
    };
    verify("a package above", &sources, &case);
}

#[test]
fn config_check_tells_the_unread_place_of_the_target_whose_tests_run() {
    let sources = [
        ("Cargo.toml", PACKAGE),
        (
            "src/lib.rs",
            "mod known;\npub fn run() { #[path = \"low.rs\"] mod low; low::go(); }\n",
        ),
        ("src/known.rs", RUNS),
        ("src/low.rs", "pub fn go() {}\n#[test]\nfn runs() {}\n"),
        (
            "examples/show.rs",
            "fn main() { #[path = \"../parts/far.rs\"] mod far; far::go(); }\n",
        ),
        ("parts/far.rs", "pub fn go() {}\n"),
    ];
    let case = Case {
        argv: &["cargo", "test", "--lib", "--"],
        groups: &[(&["**"], &["known::"])],
        findings: &[(
            "src/low.rs",
            "the reading is incomplete at src/lib.rs:2: file of a Rust module",
        )],
        ..RUST
    };
    verify("an unread example", &sources, &case);
}

#[test]
fn config_check_tells_of_a_file_behind_a_procedural_macro_of_the_project() {
    let user = PACKAGE.to_owned()
        + "[workspace]\nmembers = [\"mac\"]\n[dependencies]\nmac = {path = \"mac\"}\n";
    let sources = [
        ("Cargo.toml", user.as_str()),
        ("src/lib.rs", "mod known;\nmac::pass! { mod low; }\n"),
        ("src/known.rs", RUNS),
        ("src/low.rs", RUNS),
        ("mac/Cargo.toml", PROCEDURE),
        ("mac/src/lib.rs", PASS),
    ];
    let case = Case {
        groups: &[(&["**"], &["known::"])],
        findings: &[(
            "src/low.rs",
            "the reading is incomplete at src/lib.rs:2: file of a Rust module declared in an unread macro",
        )],
        ..RUST
    };
    verify("a procedural macro", &sources, &case);
}

#[test]
fn config_check_finds_the_library_of_a_package_named_with_a_dash() {
    let manifest = PACKAGE.replace("top", "my-lib") + "[lib]\ndoctest = false\n";
    let sources = [
        ("Cargo.toml", manifest.as_str()),
        ("src/my_lib.rs", "mod known;\nmod low;\n"),
        ("src/known.rs", RUNS),
        ("src/low.rs", RUNS),
    ];
    let case = Case {
        groups: &[(&["**"], &["known::"])],
        findings: &[("src/low.rs", UNSELECTED)],
        ..RUST
    };
    verify("a dash", &sources, &case);
}

#[test]
fn config_check_reads_the_files_a_macro_of_the_tested_package_declares_in_another() {
    let one = PACKAGE.replace("top", "one");
    let two = PACKAGE.replace("top", "two") + "[dependencies]\none = {path = \"../one\"}\n";
    let library = "mod known;\n\
        #[macro_export] macro_rules! part { ($name:ident) => { mod $name; } }\n\
        pub fn run() { #[path = \"low.rs\"] mod low; low::go(); }\n";
    let sources = [
        ("Cargo.toml", "[workspace]\nmembers = [\"one\", \"two\"]\n"),
        ("one/Cargo.toml", &one),
        ("one/src/lib.rs", library),
        ("one/src/known.rs", RUNS),
        ("one/src/low.rs", "pub fn go() {}\n"),
        ("two/Cargo.toml", &two),
        ("two/src/lib.rs", "one::part!(deep);\n"),
        ("two/src/deep.rs", RUNS),
    ];
    let case = Case {
        argv: &["cargo", "test", "-p", "one", "--"],
        groups: &[(&["**"], &["known::"])],
        ..RUST
    };
    verify("a macro of the tested package", &sources, &case);
}
