// DECISION: D272
use crate::shared::project_model::VERSION;
use crate::shared::testing::tests::{initialized, invoke, synchronize};
use std::{fs, path::Path};

const PROJECT: &str = ".agentrig/project.yaml";
const TOOLS: &str = ".agentrig/tools.yaml";
const CAPABILITIES: &str = "capabilities:\n  lint: true\n";

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

fn replace(root: &Path, path: &str, old: &str, new: &str) -> String {
    let text = read(root, path);
    assert!(text.contains(old), "{text}");
    let text = text.replacen(old, new, 1);
    fs::write(root.join(path), &text).unwrap();
    text
}

fn refused(root: &Path) -> String {
    let before = [PROJECT, TOOLS].map(|path| read(root, path));
    let synced = invoke(root, &["sync"]);
    assert_eq!(synced.code, Some(2), "{}", synced.output());
    assert_eq!([PROJECT, TOOLS].map(|path| read(root, path)), before);
    synced.stderr
}

#[test]
fn sync_adds_new_settings_with_their_defaults_and_keeps_what_the_project_wrote() {
    let (_temp, root) = initialized();
    replace(&root, PROJECT, "  service: .agentrig\n", "");
    replace(&root, PROJECT, CAPABILITIES, "");
    let kept = replace(&root, PROJECT, "paths:\n", "# why\npaths:\n  # these\n");
    let tools = replace(
        &root,
        TOOLS,
        "entries:",
        "# set\nrecognize: ['x/*']\nentries:",
    );
    let synced = synchronize(&root);
    assert!(synced.contains(&format!("updated {PROJECT}\n")), "{synced}");
    let completed = kept.replacen("paths:\n", "paths:\n  service: .agentrig\n", 1);
    assert_eq!(read(&root, PROJECT), completed + CAPABILITIES);
    assert_eq!(read(&root, TOOLS), tools);
    assert_eq!(
        synchronize(&root),
        "the generated files match the configuration\n"
    );
}

#[test]
fn sync_adopts_the_running_version_that_other_commands_refuse() {
    let (_temp, root) = initialized();
    let current = read(&root, PROJECT);
    let pinned = format!("runtime: {VERSION}\n");
    replace(&root, PROJECT, &pinned, "runtime: 0.0.1\n");
    let checked = invoke(&root, &["config-check"]);
    assert_ne!(checked.code, Some(0), "{}", checked.output());
    synchronize(&root);
    assert_eq!(read(&root, PROJECT), current);
}

#[test]
fn sync_changes_only_the_version_and_keeps_the_comment_and_the_line_endings() {
    let (_temp, root) = initialized();
    let pinned = format!("runtime: {VERSION}\n");
    replace(&root, PROJECT, "  service: .agentrig\n", "");
    replace(&root, PROJECT, CAPABILITIES, "");
    let old = replace(&root, PROJECT, &pinned, "runtime: 0.0.1  # why: 'old'\n");
    fs::write(root.join(PROJECT), old.replace('\n', "\r\n")).unwrap();
    synchronize(&root);
    let current =
        old.replacen("0.0.1", VERSION, 1)
            .replacen("paths:\n", "paths:\n  service: .agentrig\n", 1);
    let expected = (current + CAPABILITIES).replace('\n', "\r\n");
    assert_eq!(read(&root, PROJECT), expected);
}

#[test]
fn sync_refuses_a_setting_the_rig_does_not_have_by_its_name() {
    let (_temp, root) = initialized();
    replace(&root, TOOLS, "entries:", "retired: true\nentries:");
    let reason = refused(&root);
    for named in [TOOLS, "retired"] {
        assert!(reason.contains(named), "{reason}");
    }
}

#[test]
fn sync_refuses_a_layout_it_cannot_add_a_setting_to() {
    let (_temp, root) = initialized();
    replace(&root, PROJECT, CAPABILITIES, "capabilities: {}\n");
    let reason = refused(&root);
    for named in [PROJECT, "lint"] {
        assert!(reason.contains(named), "{reason}");
    }
}
