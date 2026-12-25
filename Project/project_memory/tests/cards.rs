// DECISION: D282
use super::consumer::{LEDGER as CHECK, accepts, append, card, committed, consumer, edit, rejects};
use crate::tests::{git, invoke, write};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MISPLACED: [(&[&str], &str); 4] = [
    (
        &["notes/Backlog/RIG-207.md", "notes/Plan/RIG-207.md"],
        "RIG-207 lies in both notes/Backlog/RIG-207.md and notes/Plan/RIG-207.md",
    ),
    (
        &["notes/Plan/207.md"],
        "notes/Plan/207.md: a card is named RIG-207.md or RIG-207/",
    ),
    (
        &["notes/Plan/RIG-207/assets/plot.svg"],
        "notes/Plan/RIG-207: a card directory holds its card RIG-207.md",
    ),
    (
        &[
            "notes/Plan/RIG-207/RIG-207.md",
            "notes/Plan/RIG-207/notes.txt",
        ],
        "notes/Plan/RIG-207/notes.txt: a card directory holds only RIG-207.md, assets/, results/ and scenarios.md",
    ),
];
const OUT_OF_SCOPE: &str = "## Out of scope\n\nSpeeding the checks up.\n";
const TEXT: [(&str, &str, &str); 8] = [
    ("# RIG-1 —", "# RIG-2 —", "the first line of a card is"),
    (" Explain slow checks", "", "the first line of a card is"),
    (
        OUT_OF_SCOPE,
        "",
        "notes/Backlog/RIG-1.md: a card needs the section Out of scope",
    ),
    (
        "checks up.\n",
        "checks up.\n\n## Result\n\nDone.\n",
        "notes/Backlog/RIG-1.md: Result is no card section; a card has the sections Goal, Criteria, Out of scope, then Constraints, Materials, Open, Defect",
    ),
    (
        "checks up.\n",
        "checks up.\n\n## Goal\n\nAgain.\n",
        "notes/Backlog/RIG-1.md: the section Goal comes twice or out of order",
    ),
    (
        "Speeding the checks up.",
        "",
        "notes/Backlog/RIG-1.md: the section Out of scope is empty",
    ),
    (
        "### AC1.",
        "### AC2. Show the slowest check first\n\n### AC2.",
        "notes/Backlog/RIG-1.md: AC2 heads two criteria",
    ),
    (
        "### AC1.",
        "### AC1",
        "notes/Backlog/RIG-1.md: ### AC1 Show which check takes the time is no criterion",
    ),
];
const AC1_ROW: &str = "| a slow check | the gate runs | its time is shown |\n";
const AC2: &str =
    "\n### AC2. Show the slowest check first\n\nThe gate orders the checks by time.\n";
const AC2_ROWS: &str = "## AC2\n\n| Given | When | Then |\n| --- | --- | --- |\n| two checks | the gate runs | the slower one comes first |\n";
const OPEN: &str = "\n## Open\n\nWhich checks count as slow?\n";
const DEFECT: &str =
    "\n## Defect\n\nThe gate lost the time of a check. No check could have caught it.\n";
const PRIOR: &str = "## Context\n\nA check appeared slow.\n\n## Proposal\n\nShow which check takes the time.\n\n## Expected benefit\n\nLocate avoidable delays.\n";
const LAYOUTS: [(&str, &str, Option<&str>); 4] = [
    ("notes/Archive/RIG-1.md", "", None),
    (
        "notes/Archive/RIG-1.md",
        "\n## Result\n\nDone.\n",
        Some("notes/Archive/RIG-1.md: Context is no card section"),
    ),
    (
        "notes/Backlog/RIG-1.md",
        "",
        Some("notes/Backlog/RIG-1.md: Context is no card section"),
    ),
    (
        "notes/Plan/RIG-1.md",
        "",
        Some("notes/Plan/RIG-1.md: Context is no card section"),
    ),
];
const REGISTRIES: [&str; 4] = [
    "notes/Archive/Plan.md",
    "notes/Archive/Plan/001.md",
    "notes/Archive/Backlog.md",
    "notes/Archive/Backlog/001.md",
];

fn place(root: &Path, paths: &[&str]) {
    for path in paths {
        let card_file = path.ends_with(".md");
        if card_file {
            card(root, path, "");
        } else {
            write(root, path, "Material.\n");
        }
    }
}

fn untested_criterion(root: &Path, place: &str) -> PathBuf {
    let path = card(root, place, "");
    edit(&path, AC1_ROW, &format!("{AC1_ROW}{AC2}"));
    path
}

#[test]
fn initialized_memory_checks_its_cards() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let initialized = invoke(&root, &["init", "--key", "RIG", "--skills", "guides"]);
    assert_eq!(initialized.code, Some(0), "{}", initialized.output());
    assert!(root.join("guides/edit-backlog/SKILL.md").is_file());
    accepts(&root);
    let path = card(&root, "Ledger/Backlog/RIG-1.md", "");
    accepts(&root);
    edit(&path, OUT_OF_SCOPE, "");
    let refusal = "Ledger/Backlog/RIG-1.md: a card needs the section Out of scope";
    rejects(&root, CHECK, refusal);
}

#[test]
fn misplaced_cards_are_refused_by_name() {
    for (paths, diagnostic) in MISPLACED {
        let (_temp, root) = consumer();
        place(&root, paths);
        rejects(&root, CHECK, diagnostic);
    }
}

#[test]
fn a_card_directory_holds_its_card_and_materials() {
    let (_temp, root) = consumer();
    let path = card(&root, "notes/Plan/RIG-207/RIG-207.md", "");
    append(&path, "\n## Materials\n\n- assets/plot.svg — reference\n");
    for material in ["assets/plot.svg", "results/delivery.md", "scenarios.md"] {
        let path = format!("notes/Plan/RIG-207/{material}");
        write(&root, &path, "Material.\n");
    }
    accepts(&root);
}

#[test]
fn card_text_is_checked() {
    for (before, after, diagnostic) in TEXT {
        let (_temp, root) = consumer();
        let path = card(&root, "notes/Backlog/RIG-1.md", "");
        edit(&path, before, after);
        rejects(&root, CHECK, diagnostic);
    }
}

#[test]
fn a_card_that_repairs_an_error_records_it_as_its_last_section() {
    for shelf in ["Drafts", "Backlog", "Plan", "Archive"] {
        let (_temp, root) = consumer();
        append(&card(&root, &format!("notes/{shelf}/RIG-1.md"), ""), DEFECT);
        accepts(&root);
    }
    for (sections, diagnostic) in [
        ("\n## Defect\n".to_owned(), "the section Defect is empty"),
        (
            format!("{DEFECT}\n## Constraints\n\nKeep the report.\n"),
            "the section Constraints comes twice or out of order",
        ),
    ] {
        let (_temp, root) = consumer();
        append(&card(&root, "notes/Plan/RIG-1.md", ""), &sections);
        let refusal = format!("notes/Plan/RIG-1.md: {diagnostic}");
        rejects(&root, CHECK, &refusal);
    }
}

#[test]
fn each_asset_of_a_card_is_named_in_its_materials() {
    let (_temp, root) = consumer();
    let path = card(&root, "notes/Backlog/RIG-1/RIG-1.md", "");
    write(&root, "notes/Backlog/RIG-1/assets/mockup.png", "Mockup.\n");
    let refusal = "notes/Backlog/RIG-1/RIG-1.md: Materials names no assets/mockup.png; list it as - assets/mockup.png — requirement or - assets/mockup.png — reference";
    rejects(&root, CHECK, refusal);
    append(
        &path,
        "\n## Materials\n\n- assets/mockup.png — requirement\n",
    );
    accepts(&root);
}

#[test]
fn a_card_with_open_questions_does_not_enter_the_plan() {
    let (_temp, root) = consumer();
    append(&card(&root, "notes/Plan/RIG-1.md", ""), OPEN);
    let refusal = "notes/Plan/RIG-1.md: a card enters Plan/ only without the section Open";
    rejects(&root, CHECK, refusal);
}

#[test]
fn a_criterion_without_a_scenario_keeps_its_card_in_the_drafts() {
    let (_temp, root) = consumer();
    untested_criterion(&root, "notes/Drafts/RIG-1.md");
    accepts(&root);
    for place in ["notes/Backlog/RIG-2.md", "notes/Plan/RIG-2.md"] {
        untested_criterion(&root, place);
        rejects(&root, CHECK, &format!("{place}: AC2 has no scenario"));
        fs::remove_file(root.join(place)).unwrap();
    }
}

#[test]
fn the_scenarios_of_a_criterion_may_lie_in_its_scenarios_file() {
    let (_temp, root) = consumer();
    untested_criterion(&root, "notes/Plan/RIG-1/RIG-1.md");
    write(&root, "notes/Plan/RIG-1/scenarios.md", AC2_ROWS);
    accepts(&root);
}

#[test]
fn readiness_is_checked_when_a_card_enters_the_plan() {
    let (_temp, root) = committed();
    let waiting = card(&root, "notes/Drafts/RIG-1.md", "");
    let planned = card(&root, "notes/Plan/RIG-2.md", "");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "cards"]);
    append(&waiting, OPEN);
    append(&planned, OPEN);
    accepts(&root);
    fs::rename(&waiting, root.join("notes/Plan/RIG-1.md")).unwrap();
    let refusal = "notes/Plan/RIG-1.md: a card enters Plan/ only without the section Open";
    rejects(&root, CHECK, refusal);
}

#[test]
fn only_the_archive_keeps_cards_in_the_prior_sections() {
    for (place, extra, diagnostic) in LAYOUTS {
        let (_temp, root) = consumer();
        let text = format!("# RIG-1 — Explain slow checks\n\n{PRIOR}{extra}");
        write(&root, place, &text);
        match diagnostic {
            None => accepts(&root),
            Some(diagnostic) => rejects(&root, CHECK, diagnostic),
        }
    }
}

#[test]
fn the_registries_before_cards_stay_in_the_archive() {
    let (_temp, root) = consumer();
    for registry in REGISTRIES {
        write(&root, registry, "Written before cards.\n");
    }
    card(&root, "notes/Archive/RIG-2.md", "");
    accepts(&root);
}
