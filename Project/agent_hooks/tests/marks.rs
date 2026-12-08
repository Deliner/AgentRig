// DECISION: D281
use super::{hook, pre_tool, project, reason, respond, shell};
use crate::shared::testing::tests::{decide, listed};
use serde_json::{Value, json};
use std::{fs, path::Path, path::PathBuf};

const MARKED: &str =
    "def free():\n    return 0\n\n\n# DECISION: D001\ndef chosen():\n    return 1\n";
const TESTED: &str = "def helper():\n    return 0\n\n\n# INVARIANT: I001\ndef test_rule():\n    assert helper() == 0\n";

fn marked() -> (tempfile::TempDir, PathBuf) {
    let (temp, root) = project();
    decide(&root.join("Ledger"));
    let row = "| [I001](Invariants/001.md) | Rule | [test_rule](../test_rule.py) |\n";
    listed(&root.join("Ledger/Invariants.md"), row, "I002");
    fs::write(root.join("chosen.py"), MARKED).unwrap();
    fs::write(root.join("test_rule.py"), TESTED).unwrap();
    (temp, root)
}

fn replace(root: &Path, path: &str, old: &str, new: &str) -> String {
    let input = json!({"file_path": path, "old_string": old, "new_string": new});
    reason(&hook(root, "Edit", input)).to_owned()
}

fn patch(root: &Path, body: &str) -> String {
    let patch = format!("*** Begin Patch\n{body}*** End Patch\n");
    reason(&hook(root, "apply_patch", json!({"command": patch}))).to_owned()
}

#[test]
fn marked_code_changes_only_after_its_decision_is_read() {
    let (_temp, root) = marked();
    let denied = replace(&root, "chosen.py", "return 1", "return 2");
    for expected in [
        "change of code marked D001 in chosen.py",
        "`just decision D001`",
    ] {
        assert!(denied.contains(expected), "{expected}: {denied}");
    }
    assert_eq!(replace(&root, "chosen.py", "return 0", "return 3"), "");
    let rewritten = json!({"file_path": "chosen.py", "content": "def free():\n    return 0\n"});
    assert!(reason(&hook(&root, "Write", rewritten)).contains("D001"));
    let update = "*** Update File: chosen.py\n@@\n def free():\n-    return 0\n+    return 3\n";
    assert_eq!(patch(&root, update), "");
    let update = "*** Update File: chosen.py\n@@\n def chosen():\n-    return 1\n+    return 2\n";
    assert!(patch(&root, update).contains("D001"));
    assert!(patch(&root, "*** Delete File: chosen.py\n").contains("D001"));
    assert_eq!(shell(&root, "just read -- cat chosen.py"), "");
    let write = "just write -- sed -i s/0/3/ chosen.py";
    assert!(shell(&root, write).contains("`just decision D001`"));
    assert_eq!(shell(&root, "just invariant I001"), "");
    assert!(shell(&root, write).contains("D001"));
    assert_eq!(shell(&root, "just decision D001"), "");
    assert_eq!(shell(&root, write), "");
    assert_eq!(replace(&root, "chosen.py", "return 1", "return 2"), "");
}

#[test]
fn a_marked_test_changes_only_after_its_invariant_is_read_in_this_context() {
    let (_temp, root) = marked();
    let denied = replace(&root, "test_rule.py", "== 0", "== 1");
    assert!(denied.contains("`just invariant I001`"), "{denied}");
    assert_eq!(replace(&root, "test_rule.py", "return 0", "return 1"), "");
    assert_eq!(shell(&root, "just invariant I001"), "");
    assert_eq!(replace(&root, "test_rule.py", "== 0", "== 1"), "");
    let input = json!({"file_path": "test_rule.py", "old_string": "== 0", "new_string": "== 1"});
    let mut other = pre_tool(&root, "Edit", input.clone());
    other["agent_id"] = json!("subagent");
    assert!(reason(&respond(&root, &other)).contains("I001"));
    let compact = json!({"hook_event_name": "SessionStart", "source": "compact"});
    assert_ne!(respond(&root, &compact), Value::Null);
    assert!(reason(&hook(&root, "Edit", input)).contains("I001"));
}

#[test]
fn marked_code_stays_closed_while_the_registry_cannot_be_read() {
    let (_temp, root) = marked();
    fs::remove_file(root.join("Ledger/Decisions.md")).unwrap();
    let denied = replace(&root, "chosen.py", "return 1", "return 2");
    assert!(
        denied.contains("could not tell which decisions mark"),
        "{denied}"
    );
}

#[test]
fn a_mark_at_the_start_covers_the_file_and_one_in_a_block_covers_its_item() {
    let (_temp, root) = marked();
    let whole = "// DECISION: D001\n\nmod part;\n\nfn free() {}\n";
    fs::write(root.join("whole.rs"), whole).unwrap();
    assert!(replace(&root, "whole.rs", "free", "other").contains("D001"));
    let method = "struct S;\nimpl S {\n    // DECISION: D001\n    #[must_use]\n    fn chosen() -> u8 {\n        1\n    }\n    fn free() -> u8 {\n        0\n    }\n}\n";
    fs::write(root.join("method.rs"), method).unwrap();
    assert!(replace(&root, "method.rs", "        1", "        2").contains("D001"));
    assert!(replace(&root, "method.rs", "#[must_use]", "#[inline]").contains("D001"));
    assert_eq!(replace(&root, "method.rs", "        0", "        3"), "");
}
