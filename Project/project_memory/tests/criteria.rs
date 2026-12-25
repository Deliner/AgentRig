// DECISION: D282
use super::consumer::{card, edit};
use super::oracles::{PYTEST, project};
use crate::tests::{
    Run, commit_identity, configure, describe_state, git, hermetic, python_path, run, runtime,
    write,
};
use std::{fs, path::Path, path::PathBuf};
use tempfile::TempDir;

const PLANNED: &str = "Ledger/Plan/RIG-1.md";
const ARCHIVED: &str = "Ledger/Archive/RIG-1.md";
const FETCHED: &str = "refs/remotes/origin/main";
const UNBOUND: &str = "RIG-1.md: AC3 has neither `Invariant: INNN` nor `Check: manual`";
const UNRECORDED: &str =
    "RIG-1.md: AC3 names the invariant I031, which Invariants.md does not hold";
const CONTRADICTORY: &str = "RIG-1.md: AC3 has both `Invariant: INNN` and `Check: manual`";
const TAUGHT: [(&str, &str); 15] = [
    (
        "edit-invariants",
        "record what each criterion demands as an invariant with its marked test",
    ),
    (
        "edit-invariants",
        "A criterion that no program can check, such as a rule of a skill or the result of a study, has the line `Check: manual` instead and becomes no invariant. Only the user agrees to that line, together with the card (edit-backlog). When it turns out at delivery that a criterion without it cannot have a test, do not add it: leave the card undelivered",
    ),
    (
        "edit-invariants",
        "wait until the user agrees to the change of the card",
    ),
    (
        "edit-invariants",
        "Before `just ledger archive KEY-N`, start a new subagent. Give it the card with its scenarios.md, the tests of the invariants its criteria name, and each test of another invariant that the branch changed together with the rule of that invariant, and this task, kept verbatim: > Для каждого сценария найди место в тесте, которое создаёт условия из `Given`, выполняет действие из `When` и проверяет исход из `Then` с теми же значениями. Назови сценарии без такой проверки; проверки, которые проверяют не то, что сказано в сценарии, или меньше; проверки, которые пройдут и при нарушенном сценарии. Изменённый тест другого инварианта сверь так же с его правилом. Для каждого случая приведи строку сценария или правило и место в тесте. Ничего не исправляй. Отвечай на языке карточки. It gets no explanation of yours.",
    ),
    (
        "edit-invariants",
        "For each mismatch it names, repair the test and repeat the comparison.",
    ),
    (
        "edit-invariants",
        "When you disagree with one, let a run decide: break the scenario in the code on purpose and run the test. If the test fails, the mismatch is dropped; if it passes, repair the test and repeat the comparison. Remove the break from the code either way.",
    ),
    (
        "edit-invariants",
        "Deliver the card once no mismatch is left.",
    ),
    (
        "edit-invariants",
        "`just ledger archive KEY-N` and the commit that brings a card into Archive/ refuse a criterion with neither line, with both, or with an invariant that Invariants.md does not hold.",
    ),
    (
        "edit-invariants",
        "A record that gets another number at a rebase gets it in these lines too",
    ),
    (
        "execute-plan-feature",
        "write under each criterion the line `Invariant: INNN` with the recorded invariant that keeps it",
    ),
    (
        "execute-plan-feature",
        "before archiving have a new subagent compare the scenarios with the tests",
    ),
    (
        "execute-plan-feature",
        "A criterion the user agreed to mark `Check: manual` has no invariant: name in the report what confirms it. Never add that mark yourself",
    ),
    (
        "testing-discipline",
        "The test of the invariant that a line `Invariant: INNN` names creates what Given states, does what When states and checks what Then states: a refusal at 101 characters is tested at 101, not at 200.",
    ),
    (
        "testing-discipline",
        "a new subagent compares the scenarios with the tests by edit-invariants",
    ),
    (
        "testing-discipline",
        "A criterion marked `Check: manual` has no test; only the user agrees to that mark.",
    ),
];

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

fn register(root: &Path, id: &str) {
    let number = id.trim_prefix('I');
    let detail = root.join("Ledger/Invariants/001.md");
    let renamed = root.join(format!("Ledger/Invariants/{number}.md"));
    fs::rename(detail, &renamed).unwrap();
    for path in [
        renamed,
        root.join(".agentrig/oracles.yaml"),
        root.join("Project/tests/test_sample.py"),
        root.join("Ledger/Invariants.md"),
    ] {
        edit(&path, "I001", id);
    }
    let index = root.join("Ledger/Invariants.md");
    edit(&index, "001.md", &format!("{number}.md"));
    edit(&index, "Next: I002", "Next: I032");
}

fn planned(recorded: &str, line: &str) -> (TempDir, PathBuf) {
    let (temp, root) = project(&PYTEST, PYTEST.valid);
    register(&root, recorded);
    let planned = card(&root, PLANNED, "");
    let text = fs::read_to_string(&planned).unwrap();
    let (goal, rest) = text.split_once("### AC1").unwrap();
    let (first, scope) = rest.split_once("## Out of scope").unwrap();
    let third = first.replace("Check: manual", line);
    let stated = format!("{goal}### AC1{first}### AC3{third}### AC5{first}## Out of scope{scope}");
    fs::write(planned, stated).unwrap();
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

fn delivers(recorded: &str, line: &str) -> (TempDir, PathBuf) {
    let (temp, root) = planned(recorded, line);
    let moved = archived(&root);
    assert_eq!(moved.code, Some(0), "{line}: {}", moved.output());
    let delivered = committed(&root);
    assert_eq!(delivered.code, Some(0), "{line}: {}", delivered.output());
    let held = git(&root, &["ls-tree", "-r", "--name-only", "HEAD"]);
    assert!(held.lines().any(|path| path == ARCHIVED), "{held}");
    (temp, root)
}

fn refused(root: &Path, diagnostic: &str) {
    let delivered = committed(root);
    assert_eq!(delivered.code, Some(1), "{}", delivered.output());
    let named = format!("Ledger/Archive/{diagnostic}");
    assert!(
        delivered.output().contains(&named),
        "{}",
        delivered.output()
    );
}

fn refuses(line: &str, diagnostic: &str) {
    let (_temp, root) = planned("I001", line);
    let kept = archived(&root);
    assert_eq!(kept.code, Some(2), "{line}: {}", kept.output());
    let named = format!("Ledger/Plan/{diagnostic}");
    assert!(kept.stderr.contains(&named), "{}", kept.stderr);
    assert!(root.join(PLANNED).is_file());
    archived_by_hand(&root);
    refused(&root, diagnostic);
}

fn drafted(line: &str) -> (TempDir, PathBuf) {
    let (temp, root) = planned("I001", line);
    let small = root.join("Ledger/Drafts/RIG-1");
    fs::create_dir_all(&small).unwrap();
    fs::rename(root.join(PLANNED), small.join("RIG-1.md")).unwrap();
    let evidence = "AC1: seen.\nAC3: seen.\nAC5: seen.\n";
    write(&root, "Ledger/Drafts/RIG-1/results/acceptance.md", evidence);
    (temp, root)
}

// INVARIANT: I026
#[test]
fn a_card_is_delivered_only_with_a_recorded_invariant_for_each_criterion() {
    delivers("I031", "Invariant: I031");
    refuses("", UNBOUND);
    refuses("Invariant: I031", UNRECORDED);
    refuses("Invariant: I001\nInvariant: I031", UNRECORDED);
    let (_bound, small) = drafted("Invariant: I001");
    assert_eq!(archived(&small).code, Some(0));
    let (_unbound, small) = drafted("");
    let kept = archived(&small);
    assert_eq!(kept.code, Some(2), "{}", kept.output());
    assert!(kept.stderr.contains(UNBOUND), "{}", kept.stderr);
}

// INVARIANT: I027
#[test]
fn a_criterion_no_program_can_check_is_delivered_by_its_manual_mark() {
    delivers("I001", "Check: manual");
    refuses("Check: manual\nInvariant: I001", CONTRADICTORY);
}

#[test]
fn a_delivered_card_keeps_its_invariants_until_the_merge() {
    let (_temp, root) = delivers("I001", "Invariant: I001");
    edit(&root.join(ARCHIVED), "Invariant: I001", "Invariant: I031");
    refused(&root, UNRECORDED);
}

#[test]
fn a_card_in_the_archive_of_the_base_is_not_checked_again() {
    let (_temp, root) = planned("I001", "");
    git(&root, &["switch", "-q", "main"]);
    archived_by_hand(&root);
    hookless(&root, "RIG-1: Deliver the card");
    accepts_the_revision(&root);
    git(&root, &["switch", "-q", "feature/RIG-1-times"]);
    git(&root, &["merge", "-q", "--no-ff", "--no-commit", "main"]);
    let merged = committed(&root);
    assert_eq!(merged.code, Some(0), "{}", merged.output());
}

fn accepts_the_revision(root: &Path) {
    let revision = ["check", "--only", "ledger", "--revision", "HEAD"];
    let mut command = runtime(root, &revision);
    let checked = run(command.env("PATH", python_path()), "");
    assert_eq!(checked.code, Some(0), "{}", checked.output());
}

#[test]
fn a_base_of_a_remote_the_settings_do_not_name_lifts_no_check() {
    let (_temp, root) = planned("I001", "");
    archived_by_hand(&root);
    hookless(&root, "RIG-1: Deliver another card");
    git(&root, &["update-ref", FETCHED, "HEAD"]);
    refused(&root, UNBOUND);
}

fn fetched() -> (TempDir, PathBuf) {
    let (temp, root) = planned("I001", "");
    configure(&root, "git", "remote: origin\n");
    hookless(&root, "remote");
    git(&root, &["branch", "-qf", "main"]);
    git(&root, &["switch", "-qc", "delivery"]);
    archived_by_hand(&root);
    hookless(&root, "RIG-1: Deliver the card");
    git(&root, &["update-ref", FETCHED, "delivery"]);
    git(&root, &["switch", "-q", "feature/RIG-1-times"]);
    (temp, root)
}

fn merges_the_fetched_base(root: &Path) {
    git(root, &["merge", "-q", "--no-ff", "--no-commit", FETCHED]);
    let merged = committed(root);
    assert_eq!(merged.code, Some(0), "{}", merged.output());
}

#[test]
fn a_card_in_the_archive_of_the_remote_base_is_not_checked_again() {
    let (_temp, root) = fetched();
    merges_the_fetched_base(&root);
}

#[test]
fn a_clone_without_the_local_base_reads_the_archive_of_the_remote_one() {
    let (_temp, root) = fetched();
    git(&root, &["branch", "-qD", "main"]);
    merges_the_fetched_base(&root);
}

#[test]
fn a_clone_without_any_base_does_not_check_the_archive_it_received() {
    let (_temp, root) = planned("I001", "");
    archived_by_hand(&root);
    hookless(&root, "RIG-1: Deliver the card");
    git(&root, &["branch", "-qD", "main"]);
    accepts_the_revision(&root);
    let followed = committed(&root);
    assert_eq!(followed.code, Some(0), "{}", followed.output());
}

// INVARIANT: I028
#[test]
fn a_new_project_receives_the_comparison_of_scenarios_with_tests() {
    let (_temp, root) = planned("I001", "");
    for (name, rule) in TAUGHT {
        let path = root.join(".agents/skills").join(name).join("SKILL.md");
        let text = fs::read_to_string(path).unwrap();
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains(rule), "{name}: {rule}");
    }
}
