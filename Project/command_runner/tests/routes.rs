// DECISION: D254
use crate::shared::testing::tests::{configure, git, initialized, invoke};
use serde_json::json;
use std::{fs, path::Path};

const WRITING: &str = "[sh, -c, 'echo made > made && echo made > Ledger/Plan/RIG-7.md']";
const CARD: &str = "Ledger/Plan/RIG-7.md";

fn commands(root: &Path) {
    configure(
        root,
        "commands",
        &format!(
            "undeclared: {{purpose: p, argv: {WRITING}}}\n\
             declaring: {{purpose: p, argv: [sh, -c, 'echo made > {CARD}'], writes: [Ledger/Plan]}}\n\
             sandboxing: {{purpose: p, argv: {WRITING}, own_sandboxes: true}}\n\
             restating: {{purpose: p, argv: [touch, Ledger/State.md], writes: [Ledger]}}\n\
             restoring: {{purpose: p, argv: [git, checkout, --, Ledger/State.md]}}\n"
        ),
    );
}

#[test]
fn a_run_writes_under_a_shell_route_only_what_its_command_declares() {
    let (_temp, root) = initialized();
    commands(&root);
    let refused = invoke(&root, &["run", "undeclared"]);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    assert!(root.join("made").exists(), "{}", refused.output());
    assert!(!root.join(CARD).exists(), "{}", refused.output());
    for expected in ["Ledger/Plan (skill ", "edit-plan", "is not undone"] {
        assert!(refused.stderr.contains(expected), "{}", refused.stderr);
    }
    for name in ["declaring", "sandboxing"] {
        let written = invoke(&root, &["run", name]);
        assert_eq!(written.code, Some(0), "{}", written.output());
        fs::remove_file(root.join(CARD)).unwrap();
    }
}

const ESCAPES: [&str; 3] = [
    "mv Ledger moved && echo forged > moved/State.md",
    "ln Ledger/State.md linked && echo forged > linked",
    "root=$PWD && cd .. && mv \"$root\" \"$root.moved\" && echo forged > \"$root.moved/Ledger/State.md\"",
];

#[test]
fn no_move_or_link_opens_a_refused_path_to_an_unconfined_command() {
    let (_temp, root) = initialized();
    let state = root.join("Ledger/State.md");
    let kept = fs::read_to_string(&state).unwrap();
    for (index, escape) in ESCAPES.iter().enumerate() {
        let command =
            json!({format!("escape-{index}"): {"purpose": "p", "argv": ["sh", "-c", escape]}});
        configure(&root, "commands", &command.to_string());
        let escaped = invoke(&root, &["run", &format!("escape-{index}")]);
        assert_ne!(escaped.code, Some(0), "{escape}: {}", escaped.output());
        assert_eq!(fs::read_to_string(&state).unwrap(), kept, "{escape}");
    }
}

#[test]
fn a_path_program_writes_the_routed_paths_it_names() {
    let (_temp, root) = initialized();
    let named = invoke(&root, &["run", "write", "--", "touch", CARD]);
    assert_eq!(named.code, Some(0), "{}", named.output());
    let writing = [
        "run",
        "write",
        "--",
        "sh",
        "-c",
        "echo more >> Ledger/Plan/RIG-7.md",
    ];
    let hidden = invoke(&root, &writing);
    assert_ne!(hidden.code, Some(0), "{}", hidden.output());
    assert_eq!(fs::read_to_string(root.join(CARD)).unwrap(), "");
}

#[test]
fn a_missing_routed_file_refuses_a_run_that_does_not_declare_it() {
    let (_temp, root) = initialized();
    commands(&root);
    fs::remove_file(root.join("Ledger/State.md")).unwrap();
    let refused = invoke(&root, &["run", "undeclared"]);
    assert_eq!(refused.code, Some(127), "{}", refused.output());
    for expected in ["Ledger/State.md", "edit-state", "create it by an edit"] {
        assert!(refused.stderr.contains(expected), "{}", refused.stderr);
    }
    assert!(!root.join("made").exists(), "{}", refused.output());
    for allowed in [
        &["run", "read", "--", "ls", "Ledger"][..],
        &["run", "restating"],
    ] {
        let run = invoke(&root, allowed);
        assert_eq!(run.code, Some(0), "{}", run.output());
    }
}

#[test]
fn a_missing_routed_directory_is_created_empty_and_kept() {
    let (_temp, root) = initialized();
    let plan = root.join("Ledger/Plan");
    fs::remove_dir_all(&plan).unwrap();
    let reading = invoke(&root, &["run", "read", "--", "ls", "Ledger"]);
    assert_eq!(reading.code, Some(0), "{}", reading.output());
    assert!(!plan.exists(), "{}", reading.output());
    let script =
        "mkdir -p Project && echo built > Project/built && echo made > Ledger/Plan/RIG-300.md";
    let writing = invoke(&root, &["run", "write", "--", "sh", "-c", script]);
    assert_ne!(writing.code, Some(0), "{}", writing.output());
    assert!(root.join("Project/built").exists(), "{}", writing.output());
    assert_eq!(fs::read_dir(&plan).unwrap().count(), 0);
}

#[test]
fn only_git_that_the_caller_names_writes_routed_files() {
    let (_temp, root) = initialized();
    commands(&root);
    let state = root.join("Ledger/State.md");
    let staged = fs::read_to_string(&state).unwrap();
    git(&root, &["add", "Ledger/State.md"]);
    fs::write(&state, "changed").unwrap();
    let wrapped = invoke(&root, &["run", "restoring"]);
    assert_ne!(wrapped.code, Some(0), "{}", wrapped.output());
    assert_eq!(fs::read_to_string(&state).unwrap(), "changed");
    let restoring = [
        "run",
        "write",
        "--",
        "git",
        "checkout",
        "--",
        "Ledger/State.md",
    ];
    let direct = invoke(&root, &restoring);
    assert_eq!(direct.code, Some(0), "{}", direct.output());
    assert_eq!(fs::read_to_string(&state).unwrap(), staged);
}
