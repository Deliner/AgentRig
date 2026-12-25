// DECISION: D298
use crate::agent_hooks::tests::{edit, project, read_skill, skill_block};
use crate::tests::{invoke, repository, write};
use std::os::unix::fs::symlink;
use std::{fs, path::Path};

const MONEY: &str = ".agentrig/project-skills/money/SKILL.md";
const TEXT: &str = "Count money in whole cents.";
const INVOICE: &str = "src/billing/invoice.rs";

fn skill(paths: &str) -> String {
    format!("---\nname: money\ndescription: Rules for money.\n{paths}---\n\n{TEXT}\n")
}

fn owned(root: &Path, paths: &str) {
    write(root, MONEY, &skill(&format!("paths: [{paths}]\n")));
}

fn refused(root: &Path) -> String {
    let checked = invoke(root, &["config-check"]);
    assert_eq!(checked.code, Some(2), "{}", checked.output());
    checked.output()
}

// INVARIANT: I036
#[test]
fn a_project_skill_is_printed_by_its_name_and_its_reading_is_recorded() {
    let (_temp, root) = project();
    let absent = invoke(&root, &["skill", "money"]);
    assert_eq!(absent.code, Some(2), "{}", absent.output());
    assert_eq!(edit(&root, INVOICE), "");
    owned(&root, "'src/billing/**'");
    let printed = invoke(&root, &["skill", "money"]);
    assert_eq!(printed.code, Some(0), "{}", printed.output());
    assert!(printed.stdout.contains(TEXT), "{}", printed.output());
    assert_ne!(edit(&root, INVOICE), "");
    read_skill(&root, "money");
    assert_eq!(edit(&root, INVOICE), "");
}

// INVARIANT: I037
#[test]
fn a_project_skill_comes_with_the_edits_of_its_paths_alone() {
    let (_temp, root) = project();
    owned(&root, "'src/billing/**'");
    assert_eq!(edit(&root, "src/ui/menu.rs"), "");
    let stopped = edit(&root, INVOICE);
    let file = root.join(MONEY).display().to_string();
    for expected in [
        "stopped this Write call before it ran",
        "Skill money: Rules for money.",
        "Required for edit of src/billing/invoice.rs. Source: paths in .agentrig/project-skills/money/SKILL.md.",
        "Do: run `just skill money`",
        &file,
    ] {
        assert!(stopped.contains(expected), "{expected}: {stopped}");
    }
}

// INVARIANT: I038
#[test]
fn a_project_skill_joins_the_skill_of_the_rig_and_yields_to_it() {
    let (_temp, root) = project();
    owned(&root, "'Project/billing/**'");
    let source = "Project/billing/invoice.rs";
    let stopped = edit(&root, source);
    let yields = "where it contradicts a skill of the rig, follow the skill of the rig";
    let rig = skill_block(&stopped, "refactor-large-directory");
    let own = skill_block(&stopped, "money");
    assert!(!rig.is_empty() && !rig.contains(yields), "{stopped}");
    assert!(own.contains(yields), "{stopped}");
    read_skill(&root, "money");
    let left = edit(&root, source);
    let rig_command = "`just skill refactor-large-directory`";
    assert!(left.contains(rig_command), "{left}");
    read_skill(&root, "refactor-large-directory");
    assert_eq!(edit(&root, source), "");
}

#[test]
fn a_project_skill_that_could_not_be_delivered_makes_the_configuration_invalid() {
    let (_temp, root) = project();
    for (paths, reason) in [
        (
            "",
            "lists the globs of the files it applies to under `paths`",
        ),
        ("paths: []\n", "`paths` names no file the skill applies to"),
        ("paths: ['../other/**']\n", "globs must stay relative"),
    ] {
        write(&root, MONEY, &skill(paths));
        let output = refused(&root);
        assert!(output.contains(reason), "{reason}: {output}");
        assert!(output.contains(MONEY), "{output}");
    }
    owned(&root, "'src/**'");
    let directory = root.join(".agentrig/project-skills");
    fs::rename(directory.join("money"), directory.join("repair")).unwrap();
    assert!(refused(&root).contains("a skill of the rig has this name"));
    fs::rename(directory.join("repair"), root.join("elsewhere")).unwrap();
    symlink("../../elsewhere", directory.join("money")).unwrap();
    assert!(refused(&root).contains("cannot be symbolic links"));
}

#[test]
fn the_rust_section_of_the_rig_is_its_project_skill_for_rust_files() {
    let (_temp, root) = project();
    let skill = ".agentrig/project-skills/rust-1-100/SKILL.md";
    let text = fs::read_to_string(repository().join(skill)).unwrap();
    write(&root, skill, &text);
    let printed = invoke(&root, &["skill", "rust-1-100"]);
    let capability = "`bool::toggle`, `Vec::from_fn(len, f)`";
    assert!(printed.stdout.contains(capability), "{}", printed.output());
    let stopped = edit(&root, "src/main.rs");
    assert!(stopped.contains("`just skill rust-1-100`"), "{stopped}");
    let card = edit(&root, "Ledger/Plan/RIG-7.md");
    assert!(!card.contains("rust-1-100"), "{card}");
}
