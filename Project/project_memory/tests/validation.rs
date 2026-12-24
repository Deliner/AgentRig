// DECISION: D020
use super::consumer::{LEDGER, accepts, append, committed, consumer, edit, mark, record, rejects};
use crate::tests::{RECORD, git, invoke, listed, repository, snapshot};
use serde_json::Value;
use std::fs;

const EXAMPLES: [(&str, &str, &str); 3] = [
    ("rs", "fn example() {}", "//"),
    ("py", "value = 1", "#"),
    ("sh", "echo example", "#"),
];
const UNMARKED: &str = "a decision is marked in code";
const REWRITTEN: &str = "a committed choice or rule is not rewritten";

#[test]
fn a_record_is_refused_without_its_sections_or_with_an_unknown_area() {
    let (_temp, root) = consumer();
    record(&root);
    mark(&root);
    let detail = root.join("notes/Decisions/001.md");
    let incomplete = [
        (
            RECORD.replace("## Отвергнуто\n\nText.\n", ""),
            "section «Отвергнуто» is missing",
        ),
        (
            RECORD.replace("алгоритм", "вкус"),
            "is not one of: структура, модель данных",
        ),
        (
            RECORD.replace("простота", "производительность"),
            "the index gives Мотив «простота»",
        ),
        (
            RECORD.replace("## Решение\n\nText.", "## Решение\n\nAfter D001."),
            "belongs in «Почему», not in «Решение»",
        ),
    ];
    for (text, diagnostic) in incomplete {
        fs::write(&detail, text).unwrap();
        rejects(&root, LEDGER, diagnostic);
    }
    let measured = [
        ("производительность", "section «Замер» is missing"),
        ("безопасность", "section «Граница доверия» is missing"),
    ];
    let index = root.join("notes/Decisions.md");
    let mut indexed = "простота";
    for (motive, diagnostic) in measured {
        edit(&index, indexed, motive);
        fs::write(&detail, RECORD.replace("простота", motive)).unwrap();
        rejects(&root, LEDGER, diagnostic);
        indexed = motive;
    }
}

#[test]
fn a_record_names_its_own_number_and_holds_no_text_outside_its_sections() {
    let (_temp, root) = consumer();
    record(&root);
    mark(&root);
    let detail = root.join("notes/Decisions/001.md");
    let excepting = "## Исключения\n\nIt no longer holds for tests.\n";
    for (text, diagnostic) in [
        (
            RECORD.replace("# D001", "# D002"),
            "the first line of Decisions/001.md must be `# D001`",
        ),
        (
            RECORD.replace("## Область", "It no longer holds.\n\n## Область"),
            "not «It no longer holds.»",
        ),
        (
            format!("{RECORD}\n{excepting}"),
            "not «It no longer holds for tests.»",
        ),
    ] {
        fs::write(&detail, text).unwrap();
        rejects(&root, LEDGER, diagnostic);
    }
}

#[test]
fn resume_reports_a_stale_snapshot_without_writing() {
    let (_temp, root) = consumer();
    accepts(&root);
    let workspace = "## Workspace\n\nBranch: `missing`";
    edit(
        &root.join("notes/State.md"),
        "## Workspace\n\nNone.",
        workspace,
    );
    let before = snapshot(&root);
    let result = invoke(&root, &["resume"]);
    assert_eq!(result.code, Some(0), "{}", result.output());
    let report: Value = serde_json::from_str(&result.stdout).unwrap();
    assert_eq!(report["snapshot"], "stale");
    assert_eq!(snapshot(&root), before);
}

#[test]
fn rust_decision_markers_are_comments() {
    let (_temp, root) = consumer();
    record(&root);
    let source = root.join("src/lib.rs");
    fs::write(&source, "const TEXT: &str = \"// DECISION: D001\";").unwrap();
    rejects(&root, LEDGER, UNMARKED);
    mark(&root);
    accepts(&root);
}

#[test]
fn malformed_marked_sources_fail_at_the_first_file() {
    let (_temp, root) = consumer();
    record(&root);
    for name in ["src/zeta.rs", "src/alpha.rs"] {
        fs::write(root.join(name), "// DECISION: D001\nfn broken( {\n").unwrap();
    }
    let first = format!("malformed source {}", root.join("src/alpha.rs").display());
    rejects(&root, LEDGER, &first);
}

#[test]
fn source_references_name_recorded_entries() {
    let (_temp, root) = consumer();
    let source = root.join("src/lib.py");
    for (kind, identifier) in [("DECISION", "D404"), ("INVARIANT", "I404")] {
        fs::write(&source, format!("# {kind}: {identifier}\nvalue = 1\n")).unwrap();
        let diagnostic = format!("src/lib.py: {identifier} is not a recorded");
        rejects(&root, LEDGER, &diagnostic);
    }
    fs::write(&source, "value = 1\n").unwrap();
    fs::write(root.join("src/lib.cpython-313.pyc"), b"\xf3\r\r\n").unwrap();
    accepts(&root);
}

#[test]
fn a_decision_lists_each_exception_and_each_listed_exception_exists() {
    let (_temp, root) = consumer();
    record(&root);
    let source = root.join("src/lib.rs");
    let excepted =
        "fn read() -> u8 {\n    // DECISION: D001 panic-path\n    \"1\".parse().unwrap()\n}\n";
    fs::write(&source, excepted).unwrap();
    let unlisted = "remove the exception: D001 panic-path in src/lib.rs";
    rejects(&root, LEDGER, unlisted);
    let listed = "\n## Исключения\n\n[exception panic-path](../../src/lib.rs)\n";
    append(&root.join("notes/Decisions/001.md"), listed);
    accepts(&root);
    fs::write(&source, "// DECISION: D001\nfn read() -> u8 {\n    1\n}\n").unwrap();
    let absent = "restore the exception: D001 panic-path in src/lib.rs";
    rejects(&root, LEDGER, absent);
}

#[test]
fn an_exception_counts_in_a_trailing_comment_and_not_in_a_string() {
    let (_temp, root) = consumer();
    record(&root);
    let source = root.join("src/lib.rs");
    let quoted = "// DECISION: D001\nconst TEXT: &str = \"// DECISION: D001 panic-path\";\n";
    fs::write(&source, quoted).unwrap();
    accepts(&root);
    let trailing = "// DECISION: D001\nfn read() -> u8 {\n    \"1\".parse().unwrap() // DECISION: D001 panic-path\n}\n";
    fs::write(&source, trailing).unwrap();
    let unlisted = "remove the exception: D001 panic-path in src/lib.rs";
    rejects(&root, LEDGER, unlisted);
}

// DECISION: D281
#[test]
fn a_cancelled_number_stays_only_in_cards_and_test_data() {
    let (_temp, root) = committed();
    let index = root.join("notes/Decisions.md");
    edit(&index, "| D001 | Choice | алгоритм | простота |\n", "");
    fs::remove_file(root.join("notes/Decisions/001.md")).unwrap();
    rejects(&root, LEDGER, "D001 at src/lib.rs:1");
    fs::write(root.join("src/lib.rs"), "fn example() {}\n").unwrap();
    fs::create_dir_all(root.join("tests")).unwrap();
    let data = "const OLD: &str = \"D001\";\n";
    fs::write(root.join("tests/data.rs"), data).unwrap();
    accepts(&root);
    fs::write(root.join("notes/Glossary.md"), "# Glossary\n\nSee D001.\n").unwrap();
    rejects(&root, LEDGER, "D001 at notes/Glossary.md:3");
}

// INVARIANT: I025
#[test]
fn committed_decisions_checked_against_staged_memory() {
    let (_temp, root) = committed();
    let index = root.join("notes/Decisions.md");
    let detail = root.join("notes/Decisions/001.md");
    let listing = fs::read_to_string(&index).unwrap();
    fs::write(&index, listing.replace("| Choice |", "| Changed |")).unwrap();
    rejects(&root, LEDGER, REWRITTEN);
    fs::write(&index, &listing).unwrap();
    fs::write(&detail, RECORD.replace("Text.", "Changed.")).unwrap();
    git(&root, &["add", "notes/Decisions/001.md"]);
    fs::write(&detail, RECORD).unwrap();
    accepts(&root);
    rejects(&root, &["check", "--staged"], REWRITTEN);
    git(&root, &["reset", "-q"]);
    fs::write(
        &index,
        listing.replace("| D001 | Choice | алгоритм | простота |\n", ""),
    )
    .unwrap();
    fs::remove_file(&detail).unwrap();
    fs::write(root.join("src/lib.rs"), "fn example() {}\n").unwrap();
    accepts(&root);
}

// INVARIANT: I024
#[test]
fn decision_source_markers() {
    for (suffix, code, marker) in EXAMPLES {
        let (_temp, root) = consumer();
        record(&root);
        let source = root.join(format!("src/example.{suffix}"));
        fs::write(&source, code).unwrap();
        rejects(&root, LEDGER, UNMARKED);
        fs::write(&source, format!("{marker} DECISION: D001\n{code}")).unwrap();
        accepts(&root);
    }
}

// INVARIANT: I008
#[test]
fn repository_layout_and_detail_contract() {
    assert!(
        repository()
            .join("Project/cli_dispatch/README.md")
            .is_file()
    );
    assert!(repository().join("Ledger/Decisions.md").is_file());
    let (_temp, root) = consumer();
    let detail = root.join("notes/Decisions/001.md");
    fs::write(&detail, "# Unindexed").unwrap();
    rejects(&root, LEDGER, "unindexed detail");
    fs::remove_file(&detail).unwrap();
    accepts(&root);
}

#[test]
fn a_line_naming_a_cancelled_number_may_be_rewritten() {
    let (_temp, root) = committed();
    let index = root.join("notes/Decisions.md");
    listed(&index, "| D002 | Second | алгоритм | простота |\n", "D003");
    let second = root.join("notes/Decisions/002.md");
    let linked = RECORD
        .replace("D001", "D002")
        .replace("## Почему\n\nText.", "## Почему\n\nStands on D001.");
    fs::write(&second, &linked).unwrap();
    append(&root.join("src/lib.rs"), "\n// DECISION: D002\n");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "second"]);
    fs::write(&second, linked.replace("Stands on D001.", "Stands alone.")).unwrap();
    rejects(&root, LEDGER, REWRITTEN);
    edit(&index, "| D001 | Choice | алгоритм | простота |\n", "");
    fs::remove_file(root.join("notes/Decisions/001.md")).unwrap();
    edit(&root.join("src/lib.rs"), "// DECISION: D001\n", "");
    accepts(&root);
}

#[test]
fn committed_decisions_follow_a_relocated_memory() {
    let (_temp, root) = committed();
    edit(
        &root.join(".agentrig/project.yaml"),
        "memory: notes",
        "memory: relocated",
    );
    fs::rename(root.join("notes"), root.join("relocated")).unwrap();
    accepts(&root);
    edit(
        &root.join("relocated/Decisions.md"),
        "| Choice |",
        "| Changed |",
    );
    rejects(&root, LEDGER, REWRITTEN);
    let checked = invoke(&root, &["resume"]);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
}

#[test]
fn a_record_is_shown_with_what_it_stands_on_and_what_stands_on_it() {
    let (_temp, root) = committed();
    let index = root.join("notes/Decisions.md");
    listed(&index, "| D002 | Second | алгоритм | простота |\n", "D003");
    let linked = RECORD
        .replace("D001", "D002")
        .replace("## Почему\n\nText.", "## Почему\n\nFollows D001.");
    fs::write(root.join("notes/Decisions/002.md"), linked).unwrap();
    for (id, relation) in [("D002", "стоит на D001"), ("D001", "на нём стоит D002")]
    {
        let shown = invoke(&root, &["decision", id]);
        assert_eq!(shown.code, Some(0), "{}", shown.output());
        assert!(shown.stdout.contains(relation), "{}", shown.stdout);
        assert!(shown.stdout.contains("## Решение"), "{}", shown.stdout);
    }
    rejects(&root, &["invariant", "I001"], "I001 is not recorded");
}

#[test]
fn a_record_of_the_earlier_layout_takes_its_new_phrase_and_sections() {
    let (_temp, root) = committed();
    let index = root.join("notes/Decisions.md");
    let detail = root.join("notes/Decisions/001.md");
    let current = fs::read_to_string(&index).unwrap();
    let earlier =
        "| ID | Decision | Applies in |\n| [D001](Decisions/001.md) | Long choice | code |\n";
    fs::write(&index, earlier).unwrap();
    fs::write(&detail, "# D001\n\n## Decision\n\nLong.\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "earlier"]);
    fs::write(&index, current).unwrap();
    fs::write(&detail, RECORD).unwrap();
    accepts(&root);
}
