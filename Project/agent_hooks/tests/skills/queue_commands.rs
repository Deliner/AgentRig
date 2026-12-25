// DECISION: D196
use crate::agent_hooks::tests::{project, read_skill, shell};
use crate::tests::write;

const CARD: &str = "# RIG-1 — Explain slow checks\n";

#[test]
fn a_ledger_command_waits_for_the_skill_of_each_section_it_changes() {
    let (_temp, root) = project();
    write(&root, "Ledger/Backlog/RIG-1.md", CARD);

    for free in [
        "just ledger cards",
        "just ledger card RIG-1",
        "just ledger new Idea",
        "just ledger decision-number",
    ] {
        assert_eq!(shell(&root, free), "", "{free}");
    }
    let stopped = shell(&root, "just ledger select RIG-1");
    for skill in ["edit-backlog", "edit-plan"] {
        assert!(stopped.contains(skill), "{skill}: {stopped}");
    }
    read_skill(&root, "edit-backlog");
    let remaining = shell(&root, "just ledger draft RIG-1");
    assert_eq!(remaining, "");
    let planned = shell(&root, "just ledger select RIG-1");
    assert!(planned.contains("edit-plan"), "{planned}");
    read_skill(&root, "edit-plan");
    assert_eq!(shell(&root, "just ledger select RIG-1"), "");
}
