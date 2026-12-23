// DECISION: D284
// DECISION: D182
use crate::shared::testing::tests::{FAIL, GATE, invoke, project, write};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const THRESHOLDS: &str = include_str!("../../../clippy.toml");
const MANIFEST: &str = "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const RUST: &str = "rustflags: []\nmanifest: Cargo.toml\n";
const WORKSPACE: &str = "\n[workspace]\nmembers = [\"member\"]\n";
const FEATURES: &str = "
[features]
extra = []

[[bin]]
name = \"tool\"
path = \"src/bin/tool.rs\"
required-features = [\"extra\"]
";
const FIXED: &str = "pub fn narrow(value: u64) -> Option<u32> {
    u32::try_from(value).ok()
}
";
const NARROWING: &str = "pub fn narrow(value: u64) -> u32 {
    value as u32
}
";
const UNUSED: &str = "fn main() {
    let unused = 1;
}
";
const GATED: &str = "#[cfg(feature = \"extra\")]
pub fn extra(value: u64) -> u32 {
    value as u32
}
#[cfg(not(feature = \"extra\"))]
pub fn plain(value: u64) -> u32 {
    value as u32
}
pub fn always(value: u64) -> u32 {
    value as u32
}
";
const SILENCED: &str = "[env]
CLIPPY_ARGS = { value = \"--cap-lints__CLIPPY_HACKERY__allow__CLIPPY_HACKERY__\", force = true }
";

fn package(sources: &[(&str, &str)]) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, FAIL, GATE);
    write(&root, ".agentrig/rust.yaml", RUST);
    write(&root, "Cargo.toml", MANIFEST);
    write(&root, "clippy.toml", THRESHOLDS);
    for (path, text) in sources {
        write(&root, path, text);
    }
    (temp, root)
}

fn with_member() -> (TempDir, PathBuf) {
    let (temp, root) = package(&[("src/lib.rs", FIXED), ("member/src/lib.rs", NARROWING)]);
    write(&root, "Cargo.toml", &format!("{MANIFEST}{WORKSPACE}"));
    let member = MANIFEST.replace("probe", "member");
    write(&root, "member/Cargo.toml", &member);
    (temp, root)
}

fn lint(root: &Path) -> Vec<Value> {
    let result = invoke(root, &["lint", "--json"]);
    serde_json::from_str(&result.stdout).unwrap_or_else(|_| panic!("{}", result.output()))
}

fn places(root: &Path) -> Vec<String> {
    let place = |item: &Value| {
        let rule = item["rule"].as_str().unwrap();
        let path = item["path"].as_str().unwrap();
        let line = &item["line"];
        format!("{rule} {path}:{line}")
    };
    let mut places: Vec<String> = lint(root).iter().map(place).collect();
    places.sort();
    places
}

fn cause(root: &Path) -> String {
    let found = lint(root);
    let [only] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert_eq!(only["rule"], "clippy", "{only}");
    only["message"].as_str().unwrap().to_owned()
}

#[test]
fn a_member_beside_the_root_package_is_checked() {
    let (_temp, root) = with_member();
    let expected = ["clippy::as_conversions member/src/lib.rs:2"];
    assert_eq!(places(&root), expected);
}

#[test]
fn code_behind_a_feature_that_is_off_by_default_is_checked() {
    let (_temp, root) = package(&[("src/lib.rs", GATED), ("src/bin/tool.rs", UNUSED)]);
    write(&root, "Cargo.toml", &format!("{MANIFEST}{FEATURES}"));
    let library = [
        "clippy::as_conversions src/lib.rs:10",
        "clippy::as_conversions src/lib.rs:3",
        "clippy::as_conversions src/lib.rs:7",
    ];
    assert_eq!(places(&root), library);
    write(&root, "src/lib.rs", FIXED);
    let binary = ["unused_variables src/bin/tool.rs:2"];
    assert_eq!(places(&root), binary);
}

#[test]
fn the_cargo_configuration_does_not_silence_clippy() {
    let (_temp, root) = package(&[("src/lib.rs", NARROWING)]);
    write(&root, ".cargo/config.toml", SILENCED);
    let expected = ["clippy::as_conversions src/lib.rs:2"];
    assert_eq!(places(&root), expected);
}

#[test]
fn settings_weaker_than_the_rig_thresholds_are_an_error_and_stricter_ones_pass() {
    let (_temp, root) = package(&[("src/lib.rs", FIXED)]);
    let weaker = THRESHOLDS.replace("max-struct-bools = 1", "max-struct-bools = 3");
    write(&root, "clippy.toml", &weaker);
    let named = cause(&root);
    assert!(named.contains("max-struct-bools = 3"), "{named}");
    write(&root, "clippy.toml", "max-struct-bools = 1\n");
    let named = cause(&root);
    assert!(named.contains("avoid-breaking-exported-api"), "{named}");
    fs::remove_file(root.join("clippy.toml")).unwrap();
    let named = cause(&root);
    assert!(named.contains("no clippy.toml"), "{named}");
    let stricter = THRESHOLDS.replace("max-struct-bools = 1", "max-struct-bools = 0");
    write(&root, "clippy.toml", &stricter);
    assert_eq!(places(&root), Vec::<String>::new());
}

#[test]
fn settings_of_one_package_of_the_workspace_are_an_error() {
    let (_temp, root) = with_member();
    write(&root, "member/clippy.toml", THRESHOLDS);
    let named = cause(&root);
    assert!(named.contains("member/clippy.toml"), "{named}");
}
