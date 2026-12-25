// DECISION: D282
use super::consumer::{append, card, edit};
use super::oracles::{PYTEST, project};
use crate::tests::{
    Run, commit_identity, describe_state, git, hermetic, python_path, run, runtime, write,
};
use std::{fs, path::Path, path::PathBuf};
use tempfile::TempDir;

const CRITERION: &str = "### AC1. Show which check takes the time\n\nCheck: manual\n";
const PLANNED: &str = "Ledger/Plan/RIG-1.md";
const ARCHIVED: &str = "Ledger/Archive/RIG-1.md";
const UNBOUND: &str = "RIG-1.md: AC3 has neither `Invariant: INNN` nor `Check: manual`";
const UNRECORDED: &str =
    "RIG-1.md: AC3 names the invariant I031, which Invariants.md does not hold";
const CONTRADICTORY: &str = "RIG-1.md: AC3 has both `Invariant: INNN` and `Check: manual`";
const COMPARISON: &str = "> Для каждого сценария найди место в тесте, которое создаёт условия из `Given`, выполняет действие из `When` и проверяет исход из `Then` с теми же значениями. Назови сценарии без такой проверки; проверки, которые проверяют не то, что сказано в сценарии, или меньше; проверки, которые пройдут и при нарушенном сценарии. Изменённый тест другого инварианта сверь так же с его правилом. Для каждого случая приведи строку сценария или правило и место в тесте. Ничего не исправляй. Отвечай на языке карточки.";

const FILES: [(&str, &str); 3] = [
    ("Project/.gitignore", "__pycache__/\n.pytest_cache/\n"),
    (
        "Project/architecture.yaml",
        "purpose: Double numbers\nfiles:\n  .gitignore: Ignore the caches of the tests\ndirectories:\n  tests: Verify the doubling\n",
    ),
    (
        "Project/tests/architecture.yaml",
        "purpose: Verify the doubling\nfiles:\n  test_sample.py: Double a number\ndirectories: {}\n",
    ),
];

fn hookless(root: &Path, message: &str) {
    git(root, &["add", "-A"]);
    let unhooked = ["-c", "core.hooksPath=/dev/null", "commit", "-qm"];
    git(root, &[&unhooked[..], &[message]].concat());
}

fn planned(line: &str) -> (TempDir, PathBuf) {
    let (temp, root) = project(&PYTEST, PYTEST.valid);
    let stated = CRITERION.replace("AC1", "AC3");
    let stated = stated.replace("Check: manual", line);
    edit(&card(&root, PLANNED, ""), CRITERION, &stated);
    for (path, text) in FILES {
        write(&root, path, text);
    }
    commit_identity(&root);
    hookless(&root, "base");
    git(&root, &["switch", "-qc", "feature/RIG-1-times"]);
    (temp, root)
}

fn archived(root: &Path) -> Run {
    let mut command = runtime(root, &["ledger", "archive", "RIG-1"]);
    run(command.env("PATH", python_path()), "")
}

fn archived_by_hand(root: &Path) {
    let archived = root.join(ARCHIVED);
    fs::create_dir_all(archived.parent().unwrap()).unwrap();
    fs::rename(root.join(PLANNED), archived).unwrap();
}

fn committed(root: &Path) -> Run {
    describe_state(root, "Deliver the card.");
    git(root, &["add", "-A"]);
    let mut commit = hermetic("git");
    commit.args(["commit", "-qm", "RIG-1: Deliver the card"]);
    run(commit.current_dir(root).env("PATH", python_path()), "")
}

fn delivers(line: &str) {
    let (_temp, root) = planned(line);
    let moved = archived(&root);
    assert_eq!(moved.code, Some(0), "{line}: {}", moved.output());
    let delivered = committed(&root);
    assert_eq!(delivered.code, Some(0), "{line}: {}", delivered.output());
    let held = git(&root, &["ls-tree", "-r", "--name-only", "HEAD"]);
    assert!(held.lines().any(|path| path == ARCHIVED), "{held}");
}

fn refuses(line: &str, diagnostic: &str) {
    let (_temp, root) = planned(line);
    let kept = archived(&root);
    assert_eq!(kept.code, Some(2), "{line}: {}", kept.output());
    let named = format!("Ledger/Plan/{diagnostic}");
    assert!(kept.stderr.contains(&named), "{}", kept.stderr);
    assert!(root.join(PLANNED).is_file());
    archived_by_hand(&root);
    let delivered = committed(&root);
    assert_eq!(delivered.code, Some(1), "{line}: {}", delivered.output());
    let named = format!("Ledger/Archive/{diagnostic}");
    assert!(
        delivered.output().contains(&named),
        "{}",
        delivered.output()
    );
}

// INVARIANT: I026
#[test]
fn a_card_is_delivered_only_with_a_recorded_invariant_for_each_criterion() {
    delivers("Invariant: I001");
    refuses("", UNBOUND);
    refuses("Invariant: I031", UNRECORDED);
}

// INVARIANT: I027
#[test]
fn a_criterion_no_program_can_check_is_delivered_by_its_manual_mark() {
    delivers("Check: manual");
    refuses("Check: manual\nInvariant: I001", CONTRADICTORY);
}

#[test]
fn a_card_archived_before_stays_as_it_is() {
    let (_temp, root) = planned("");
    archived_by_hand(&root);
    hookless(&root, "RIG-1: Deliver the card");
    append(&root.join("Ledger/Glossary.md"), "\n");
    let later = committed(&root);
    assert_eq!(later.code, Some(0), "{}", later.output());
}

// INVARIANT: I028
#[test]
fn a_new_project_receives_the_comparison_of_scenarios_with_tests() {
    let (_temp, root) = planned("");
    let skill = |name: &str| {
        let path = root.join(".agents/skills").join(name).join("SKILL.md");
        fs::read_to_string(path).unwrap()
    };
    let invariants = skill("edit-invariants");
    assert!(invariants.contains(COMPARISON), "{invariants}");
    for name in [
        "edit-invariants",
        "execute-plan-feature",
        "testing-discipline",
    ] {
        let text = skill(name);
        for rule in ["Invariant: INNN", "Check: manual", "new subagent"] {
            assert!(text.contains(rule), "{name}: {rule}");
        }
    }
}
