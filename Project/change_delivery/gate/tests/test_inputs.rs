use super::{merge, on_a_feature_branch, staged};
use crate::tests::{Run, git, invoke, write};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const LEVEL: &str = "test-data/level.json";
const COMMAND: &str = r#"test:
  argv: [sh, -c, 'echo "RAN=[$*]"', cargo, test]
  accepts_args: true
"#;
const WRAPPED: &str = r#"test:
  argv: [sh, -c, 'echo "RAN=[$*]"', scripts/test.py]
  accepts_args: true
"#;
const CHECK: &str = "- id: rust-test
  kind: command
  command: test
  skill: guides/repair/SKILL.md
";
const SOURCES: &str = "  include: ['src/**']\n";
const INPUTS: &str = "  include: ['src/**', 'test-data/**']\n";
const MAPPED: &str = "  affected:
  - {include: ['src/**', 'test-data/**'], targets: ['known::']}
  - {include: ['src/other.rs'], targets: ['other::']}
  - {include: ['notes/**'], targets: []}
";
const UNREAD: &str = "  affected:
  - {include: ['src/**'], targets: ['known::', 'other::']}
  - {include: ['test-data/**'], targets: []}
";
const ELSEWHERE: &str = "  affected:
  - {include: ['src/**'], targets: ['known::', 'other::']}
  - {include: ['test-data/**'], targets: ['other::']}
";
const APART: &str = "  affected:
  - {include: ['src/lib.rs', 'src/known**'], targets: ['known::']}
  - {include: ['src/other.rs', 'test-data/**'], targets: ['other::']}
";
const SHARED: &str = "  affected:
  - {include: ['src/**'], targets: ['known::', 'other::']}
  - {include: ['test-data/**'], targets: ['known::']}
";
const MANIFEST: &str = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n";
const OTHER: &str = "#[test]\nfn stays() {}\n";
const SCRIPT: &str = "print(open(\"test-data/level.json\").read())\n";
const EMBEDDED: &str = r#"include_str!("../test-data/level.json")"#;

fn reading(expression: &str) -> String {
    format!("#[test]\nfn loads() {{\n    let level = {expression};\n}}\n")
}

fn embedding(commands: &str, settings: &[&str], expression: &str) -> (TempDir, PathBuf) {
    let check = [&[CHECK], settings].concat().concat();
    let (temp, root) = on_a_feature_branch(commands, &check);
    write(&root, "Cargo.toml", MANIFEST);
    write(&root, "src/lib.rs", "mod known;\nmod other;\n");
    write(&root, "src/known.rs", &reading(expression));
    write(&root, "src/other.rs", OTHER);
    write(&root, "scripts/load.py", SCRIPT);
    write(&root, LEVEL, "{}\n");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "base"]);
    (temp, root)
}

fn checked(settings: &[&str], expression: &str) -> Run {
    let (_temp, root) = embedding(COMMAND, settings, expression);
    invoke(&root, &["config-check"])
}

fn refused(result: &Run) {
    assert_ne!(result.code, Some(0), "{}", result.output());
    assert!(!result.stdout.contains("RAN="), "{}", result.stdout);
    let location = format!("ERROR [rust-test] {LEVEL}");
    for expected in [location.as_str(), "src/known.rs"] {
        assert!(result.stderr.contains(expected), "{}", result.stderr);
    }
}

fn accepted(result: &Run) {
    assert_eq!(result.code, Some(0), "{}", result.output());
    for unexpected in [LEVEL, "RAN="] {
        assert!(!result.output().contains(unexpected), "{}", result.output());
    }
}

fn change_only_the_level(root: &Path) {
    write(root, LEVEL, "{\"width\": 4}\n");
    git(root, &["add", "."]);
}

// INVARIANT: I029
#[test]
fn a_check_with_tests_sees_the_files_whose_paths_the_code_holds() {
    refused(&checked(&[SOURCES], EMBEDDED));
    accepted(&checked(&[INPUTS], EMBEDDED));
    for (map, ran) in [("", "RAN=[test]"), (MAPPED, "RAN=[test known::]")] {
        for gate in [staged, merge] {
            let (_temp, root) = embedding(COMMAND, &[INPUTS, map], EMBEDDED);
            change_only_the_level(&root);
            let result = gate(&root);
            assert_eq!(result.code, Some(0), "{}", result.output());
            assert!(result.stdout.contains(ran), "{}", result.stdout);
        }
    }
    for unseen in [
        "std::fs::read_to_string(format!(\"test-data/{name}.json\"))",
        "std::fs::read(std::path::Path::new(\"test-data\").join(\"level.json\"))",
        "std::process::Command::new(\"scripts/load.py\").status()",
        "std::process::Command::new(\"scripts/load.py\").arg(\"test-data/level.json\").status()",
    ] {
        let result = checked(&[SOURCES], unseen);
        accepted(&result);
        for remark in ["ERROR", "WARN", "rust-test", "src/known.rs"] {
            assert!(!result.output().contains(remark), "{}", result.output());
        }
    }
}

#[test]
fn a_group_that_leaves_out_the_test_holding_the_path_is_refused() {
    for map in [UNREAD, ELSEWHERE] {
        refused(&checked(&[INPUTS, map], EMBEDDED));
        for gate in [staged, merge] {
            let (_temp, root) = embedding(COMMAND, &[INPUTS, map], EMBEDDED);
            change_only_the_level(&root);
            refused(&gate(&root));
        }
    }
}

#[test]
fn a_file_of_product_code_shares_tests_with_its_source() {
    let product = format!(
        "pub fn level() -> &'static str {{\n    {EMBEDDED}\n}}\n#[cfg(test)]\nmod tests;\n"
    );
    for (map, complete) in [(MAPPED, true), (SHARED, true), (APART, false)] {
        let (_temp, root) = embedding(COMMAND, &[INPUTS, map], EMBEDDED);
        write(&root, "src/known.rs", &product);
        write(&root, "src/known/tests.rs", OTHER);
        git(&root, &["add", "."]);
        let result = invoke(&root, &["config-check"]);
        if complete {
            accepted(&result);
        } else {
            refused(&result);
            assert!(result.stderr.contains("such as stays"), "{}", result.stderr);
        }
    }
}

#[test]
fn every_form_of_a_path_known_before_the_run_is_seen() {
    for expression in [
        "include_bytes!(r\"../test-data/level.json\")",
        "std::include_str!(\"./../test-data/level.json\")",
        "include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/test-data/\", \"level.json\"))",
        "std::fs::read_to_string(\"test-data/level.json\")",
        "fs::read(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/test-data/level.json\"))",
        "File::open(\"test-data/level.json\")",
        "assert_eq!(include_str!(\"../test-data/level.json\"), \"{}\")",
    ] {
        refused(&checked(&[SOURCES], expression));
    }
}

#[test]
fn a_path_that_leads_to_no_file_of_the_project_is_left_to_the_compiler() {
    for expression in [
        "include_str!(\"../test-data/missing.json\")",
        "include_str!(\"../../../../test-data/level.json\")",
        "include_str!(concat!(env!(\"OUT_DIR\"), \"/test-data/level.json\"))",
        "\"include_str!(\\\"../test-data/level.json\\\")\"",
    ] {
        accepted(&checked(&[SOURCES], expression));
    }
}

#[test]
fn a_path_through_a_symlink_names_the_file_it_leads_to() {
    for (link, target, expression) in [
        (
            "src/data",
            "../test-data",
            "include_str!(\"data/level.json\")",
        ),
        (
            "src/data.json",
            "../test-data/level.json",
            "include_str!(\"data.json\")",
        ),
    ] {
        let (_temp, root) = embedding(COMMAND, &[SOURCES], expression);
        std::os::unix::fs::symlink(target, root.join(link)).unwrap();
        git(&root, &["add", "."]);
        refused(&invoke(&root, &["config-check"]));
    }
    let (_temp, root) = embedding(COMMAND, &[SOURCES], "std::fs::read(\"src/loop\")");
    std::os::unix::fs::symlink("loop", root.join("src/loop")).unwrap();
    git(&root, &["add", "."]);
    accepted(&invoke(&root, &["config-check"]));
}

#[test]
fn a_check_that_maps_tests_behind_a_script_sees_the_paths_too() {
    let (_temp, root) = embedding(WRAPPED, &[SOURCES, MAPPED], EMBEDDED);
    refused(&invoke(&root, &["config-check"]));
    let (_temp, root) = embedding(WRAPPED, &[SOURCES], EMBEDDED);
    accepted(&invoke(&root, &["config-check"]));
}

#[test]
fn a_read_imported_by_name_is_seen_and_a_name_of_the_project_is_not() {
    let (_temp, root) = embedding(
        COMMAND,
        &[SOURCES],
        "read_to_string(\"test-data/level.json\")",
    );
    accepted(&invoke(&root, &["config-check"]));
    let imported = [
        "use std::fs::read_to_string;\n",
        &reading("read_to_string(\"test-data/level.json\")"),
    ];
    write(&root, "src/known.rs", &imported.concat());
    refused(&invoke(&root, &["config-check"]));
    let read = reading("read_to_string(\"test-data/level.json\")");
    let apart = [
        &read,
        "mod tests {\nuse std::fs::read_to_string;\n",
        &reading("read_to_string(path)"),
        "}\n",
    ];
    write(&root, "src/known.rs", &apart.concat());
    accepted(&invoke(&root, &["config-check"]));
    let handed = |line| format!("use std::fs::read_to_string;\nmod tests {{\n{line}\n{read}}}\n");
    for line in ["use super::*;", "use super::read_to_string;"] {
        write(&root, "src/known.rs", &handed(line));
        refused(&invoke(&root, &["config-check"]));
    }
}

#[test]
fn a_read_taken_from_the_crate_is_seen_only_where_its_root_imports_it() {
    let (_temp, root) = embedding(COMMAND, &[SOURCES], "1");
    let read = reading("read_to_string(\"test-data/level.json\")");
    for line in ["use crate::*;", "use crate::read_to_string;"] {
        let nested = format!("use std::fs::read_to_string;\nmod tests {{\n{line}\n{read}}}\n");
        write(&root, "src/known.rs", &nested);
        write(&root, "src/lib.rs", "mod known;\nmod other;\n");
        accepted(&invoke(&root, &["config-check"]));
        write(&root, "src/known.rs", OTHER);
        write(
            &root,
            "src/lib.rs",
            &format!("mod known;\nmod other;\n{nested}"),
        );
        let result = invoke(&root, &["config-check"]);
        assert_eq!(result.code, Some(1), "{}", result.output());
        assert!(
            result.output().contains("src/lib.rs"),
            "{}",
            result.output()
        );
    }
}

#[test]
fn a_file_that_is_no_rust_text_holds_no_path() {
    let (_temp, root) = embedding(COMMAND, &[INPUTS], EMBEDDED);
    std::fs::write(root.join("test-data/latin.txt"), b"\xe9\n").unwrap();
    std::fs::create_dir_all(root.join("fixtures")).unwrap();
    std::fs::write(root.join("fixtures/latin.rs"), b"// \xe9\n").unwrap();
    std::fs::write(root.join("src/latin.rs"), b"// \xe9\n").unwrap();
    git(&root, &["add", "."]);
    accepted(&invoke(&root, &["config-check"]));
}
