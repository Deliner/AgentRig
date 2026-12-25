// DECISION: D282
use super::consumer::{accepts, card, committed, consumer, edit, rejects};
use crate::tests::{git, invoke, write};
use std::{fs, path::Path, thread};

const OPEN: &str = "\n## Open\n\nWhich checks count as slow?\n";

fn shows(root: &Path, args: &[&str]) -> String {
    let result = invoke(root, args);
    assert_eq!(result.code, Some(0), "{}", result.output());
    result.output()
}

fn changes(root: &Path, args: &[&str]) -> String {
    let output = shows(root, args);
    assert!(output.contains("PASS [ledger]"), "{output}");
    output
}

fn changes_at_once(root: &Path, requests: &[[&str; 3]]) {
    thread::scope(|scope| {
        let running: Vec<_> = requests
            .iter()
            .map(|request| scope.spawn(move || changes(root, request)))
            .collect();
        for request in running {
            request.join().unwrap();
        }
    });
}

#[test]
fn drafts_created_at_once_all_stay_under_their_own_numbers() {
    let (_temp, root) = committed();
    let titles = ["Fifth", "First", "Fourth", "Second", "Sixth", "Third"];

    changes_at_once(&root, &titles.map(|title| ["ledger", "new", title]));

    let mut kept: Vec<String> = (1..=titles.len())
        .map(|number| {
            let name = format!("RIG-{number}");
            let path = root.join("notes/Drafts").join(format!("{name}.md"));
            let text = fs::read_to_string(path).unwrap();
            let title = text.strip_prefix(&format!("# {name} — ")).unwrap();
            title.trim_end().to_owned()
        })
        .collect();
    kept.sort();
    assert_eq!(kept, titles);
}

#[test]
fn cards_moved_at_once_keep_every_link_to_them() {
    let (_temp, root) = consumer();
    let names = ["RIG-1", "RIG-2", "RIG-3", "RIG-4", "RIG-5", "RIG-6"];
    for name in names {
        card(&root, &format!("notes/Drafts/{name}.md"), "");
    }
    let links = |section: &str| {
        let lines = names.map(|name| format!("[{name}]({section}/{name}.md)\n"));
        lines.concat()
    };
    write(&root, "notes/Notes.md", &links("Drafts"));

    changes_at_once(&root, &names.map(|name| ["ledger", "accept", name]));

    let kept = fs::read_to_string(root.join("notes/Notes.md")).unwrap();
    assert_eq!(kept, links("Backlog"));
}

#[test]
fn cards_are_listed_by_section_and_read_by_number() {
    let (_temp, root) = consumer();
    card(&root, "notes/Backlog/RIG-5.md", "");
    card(&root, "notes/Archive/RIG-2.md", "");
    card(&root, "notes/Plan/RIG-7/RIG-7.md", "");
    write(
        &root,
        "notes/Plan/RIG-7/results/acceptance.md",
        "Pending.\n",
    );

    let listed = shows(&root, &["ledger", "cards"]);
    let expected = "Drafts:\n  (empty)\nBacklog:\n  RIG-5 — Explain slow checks\nPlan:\n  RIG-7 — Explain slow checks\nArchive: 1";
    assert!(listed.contains(expected), "{listed}");
    let archived = shows(&root, &["ledger", "cards", "archive"]);
    assert!(
        archived.contains("RIG-2 — Explain slow checks"),
        "{archived}"
    );
    let shown = shows(&root, &["ledger", "card", "RIG-7"]);
    for part in [
        "## Goal",
        "Section: Plan",
        "File: notes/Plan/RIG-7/RIG-7.md",
        "Also: notes/Plan/RIG-7/results/acceptance.md",
    ] {
        assert!(shown.contains(part), "{part}: {shown}");
    }
    rejects(
        &root,
        &["ledger", "card", "RIG-999"],
        "there is no card RIG-999",
    );
}

#[test]
fn a_new_draft_takes_a_number_no_card_ever_had() {
    let (_temp, root) = committed();
    card(&root, "notes/Drafts/RIG-229.md", "");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "card"]);

    changes(&root, &["ledger", "delete", "RIG-229"]);
    changes(&root, &["ledger", "new", "Explain slow checks"]);

    let draft = fs::read_to_string(root.join("notes/Drafts/RIG-230.md")).unwrap();
    assert_eq!(draft, "# RIG-230 — Explain slow checks\n");
    rejects(&root, &["ledger", "new", " "], "a card needs a title");
}

#[test]
fn a_new_draft_leaves_out_the_number_a_branch_carries() {
    let (_temp, root) = committed();
    card(&root, "notes/Drafts/RIG-229.md", "");
    git(&root, &["branch", "task/RIG-229-checks"]);

    changes(&root, &["ledger", "delete", "RIG-229"]);
    changes(&root, &["ledger", "new", "Explain slow checks"]);

    let draft = fs::read_to_string(root.join("notes/Drafts/RIG-230.md")).unwrap();
    assert_eq!(draft, "# RIG-230 — Explain slow checks\n");
}

#[test]
fn a_card_moves_with_its_directory_and_the_links_to_it() {
    let (_temp, root) = consumer();
    let draft = card(&root, "notes/Drafts/RIG-5/RIG-5.md", "");
    write(
        &root,
        "notes/Drafts/RIG-5/results/acceptance.md",
        "Pending.\n",
    );
    card(&root, "notes/Drafts/RIG-7.md", "After: RIG-5");
    write(
        &root,
        "notes/Notes.md",
        "[card](Drafts/RIG-5/RIG-5.md#goal)\n",
    );
    let text = fs::read_to_string(&draft).unwrap();

    changes(&root, &["ledger", "accept", "RIG-5"]);
    changes(&root, &["ledger", "accept", "RIG-7"]);
    changes(&root, &["ledger", "select", "RIG-5", "RIG-7"]);
    let deferred = changes(&root, &["ledger", "defer", "RIG-5"]);
    assert!(
        deferred.contains("RIG-7 waits for it by After"),
        "{deferred}"
    );
    changes(&root, &["ledger", "draft", "RIG-5"]);
    changes(&root, &["ledger", "accept", "RIG-5"]);
    changes(&root, &["ledger", "select", "RIG-5"]);
    changes(&root, &["ledger", "archive", "RIG-5"]);

    let moved = root.join("notes/Archive/RIG-5");
    assert_eq!(fs::read_to_string(moved.join("RIG-5.md")).unwrap(), text);
    assert!(moved.join("results/acceptance.md").is_file());
    let link = fs::read_to_string(root.join("notes/Notes.md")).unwrap();
    assert_eq!(link, "[card](Archive/RIG-5/RIG-5.md#goal)\n");
}

// DECISION: D298
#[test]
fn a_card_move_rewrites_a_project_skill_only_in_master() {
    let (_temp, root) = consumer();
    card(&root, "notes/Drafts/RIG-1.md", "");
    let file = ".agentrig/project-skills/money/SKILL.md";
    let head = "---\nname: money\ndescription: Rules.\npaths: ['src/**']\n---\n";
    let text = format!("{head}\n[card](../../../notes/Drafts/RIG-1.md)\n");
    write(&root, file, &text);
    let skill = root.join(file);

    changes(&root, &["ledger", "accept", "RIG-1"]);
    assert_eq!(fs::read_to_string(&skill).unwrap(), text);

    changes(&root, &["ledger", "draft", "RIG-1"]);
    shows(&root, &["master"]);
    changes(&root, &["ledger", "accept", "RIG-1"]);
    let moved = text.replace("Drafts", "Backlog");
    assert_eq!(fs::read_to_string(skill).unwrap(), moved);
}

#[test]
fn an_unready_or_misplaced_card_does_not_move() {
    let (_temp, root) = consumer();
    card(&root, "notes/Drafts/RIG-1.md", "");
    let open = card(&root, "notes/Drafts/RIG-2.md", "");
    super::consumer::append(&open, OPEN);
    let unruled = card(&root, "notes/Drafts/RIG-3.md", "");
    edit(
        &unruled,
        "### AC1. Show which check takes the time",
        "Show it.",
    );
    card(&root, "notes/Backlog/RIG-4.md", "");
    let unsettled = card(&root, "notes/Backlog/RIG-6.md", "");

    rejects(
        &root,
        &["ledger", "accept", "RIG-2"],
        "only without the section Open",
    );
    rejects(
        &root,
        &["ledger", "accept", "RIG-3"],
        "only with a criterion",
    );
    rejects(
        &root,
        &["ledger", "select", "RIG-1"],
        "RIG-1 lies in Drafts/",
    );
    super::consumer::append(&unsettled, OPEN);
    rejects(
        &root,
        &["ledger", "select", "RIG-4", "RIG-6"],
        "only without the section Open",
    );

    assert!(root.join("notes/Backlog/RIG-4.md").is_file());
    rejects(&root, &["check", "--only", "ledger"], "(line ");
}

#[test]
fn only_a_card_nothing_names_is_deleted() {
    let (_temp, root) = consumer();
    card(&root, "notes/Drafts/RIG-5/RIG-5.md", "");
    card(&root, "notes/Drafts/RIG-7.md", "After: RIG-5");
    write(&root, "notes/Notes.md", "[card](Drafts/RIG-5/RIG-5.md)\n");
    card(&root, "notes/Archive/RIG-2.md", "");

    let refused = invoke(&root, &["ledger", "delete", "RIG-5"]);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    for place in ["notes/Notes.md:1", "notes/Drafts/RIG-7.md:3"] {
        assert!(
            refused.stderr.contains(place),
            "{place}: {}",
            refused.stderr
        );
    }
    rejects(
        &root,
        &["ledger", "delete", "RIG-2"],
        "a delivered card is not deleted",
    );
    rejects(
        &root,
        &["ledger", "delete", "RIG-9"],
        "there is no card RIG-9",
    );
    changes(&root, &["ledger", "delete", "RIG-7"]);
    write(&root, "notes/Notes.md", "No link.\n");
    write(&root, ".tmp/RIG-5/probe.sh", "probe");
    write(&root, ".tmp/RIG-55/probe.sh", "neighbour");
    changes(&root, &["ledger", "delete", "RIG-5"]);

    assert!(!root.join("notes/Drafts/RIG-5").exists());
    assert!(!root.join(".tmp/RIG-5").exists());
    assert!(root.join(".tmp/RIG-55/probe.sh").exists());
    accepts(&root);
}

#[test]
fn a_change_stays_when_the_ledger_check_then_fails() {
    let (_temp, root) = consumer();
    write(&root, "notes/State.md", "# State\n");

    let result = invoke(&root, &["ledger", "new", "Explain slow checks"]);

    assert_ne!(result.code, Some(0), "{}", result.output());
    assert!(root.join("notes/Drafts/RIG-1.md").is_file());
}

#[test]
fn the_next_decision_number_is_shown_without_a_change() {
    let (_temp, root) = committed();
    let index = root.join("notes/Decisions.md");
    let before = fs::read_to_string(&index).unwrap();

    let shown = shows(&root, &["ledger", "decision-number"]);

    assert!(shown.contains("D002"), "{shown}");
    assert_eq!(fs::read_to_string(&index).unwrap(), before);
}

#[test]
fn a_draft_of_small_work_is_archived_once_every_criterion_has_its_evidence() {
    let (_temp, root) = consumer();
    let draft = card(&root, "notes/Drafts/RIG-5/RIG-5.md", "");
    let archive = ["ledger", "archive", "RIG-5"];
    let evidence = "notes/Drafts/RIG-5/results/acceptance.md";

    rejects(&root, &archive, "AC1 has no evidence");
    write(&root, evidence, "AC10 is met by a test.\n");
    rejects(&root, &archive, "AC1 has no evidence");
    write(&root, evidence, "- AC1: met by a test.\n");
    let text = fs::read_to_string(&draft).unwrap();
    super::consumer::append(&draft, OPEN);
    rejects(&root, &archive, "only without the section Open");
    let unruled = text.replace("| a slow check | the gate runs | its time is shown |\n", "");
    fs::write(&draft, unruled).unwrap();
    rejects(&root, &archive, "AC1 has no scenario");
    fs::write(&draft, text).unwrap();
    changes(&root, &archive);
    assert!(root.join("notes/Archive/RIG-5/RIG-5.md").is_file());

    card(&root, "notes/Backlog/RIG-6.md", "");
    let misplaced = "`ledger archive` moves a card from Plan/ or Drafts/ to Archive/";
    rejects(&root, &["ledger", "archive", "RIG-6"], misplaced);
}
