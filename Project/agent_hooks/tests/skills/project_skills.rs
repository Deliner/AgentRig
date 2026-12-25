// DECISION: D298
use crate::agent_hooks::tests::{edit, hook, project, read_skill, skill_block};
use crate::tests::{initialized, invoke, repository, write};
use serde_json::{Value, json};
use std::os::unix::fs::symlink;
use std::{fs, path::Path};

const MONEY: &str = ".agentrig/project-skills/money/SKILL.md";
const TEXT: &str = "Count money in whole cents.";
const INVOICE: &str = "src/billing/invoice.rs";
const SERVED: &str = "svc/project-skills/money/SKILL.md";

fn skill(paths: &str) -> String {
    format!("---\nname: money\ndescription: Rules for money.\n{paths}---\n\n{TEXT}\n")
}

fn owned(root: &Path, paths: &str) {
    write(root, MONEY, &skill(&format!("paths: [{paths}]\n")));
}

fn answer(root: &Path, path: &str) -> Value {
    hook(root, "Write", json!({"file_path": path}))
}

fn refused(root: &Path) -> String {
    let checked = invoke(root, &["config-check"]);
    assert_eq!(checked.code, Some(2), "{}", checked.output());
    checked.output()
}

fn served(root: &Path, service: &str) {
    let settings = root.join(".agentrig/project.yaml");
    let text = fs::read_to_string(&settings).unwrap();
    let moved = text.replace("  service: .agentrig\n", &format!("  service: {service}\n"));
    assert_ne!(moved, text);
    fs::write(settings, moved).unwrap();
}

fn closed(root: &Path) {
    let denied = edit(root, SERVED);
    let (_, protected) = denied
        .split_once("Agents do not change the protected ")
        .unwrap();
    assert!(protected.contains(SERVED), "{denied}");
}

// INVARIANT: I036
#[test]
fn a_project_skill_is_printed_by_its_name_and_its_reading_is_recorded() {
    let (_temp, root) = project();
    let absent = invoke(&root, &["skill", "money"]);
    assert_eq!(absent.code, Some(2), "{}", absent.output());
    let unknown = "no skill named `money`";
    assert!(absent.stderr.contains(unknown), "{}", absent.output());
    assert_eq!(answer(&root, INVOICE), Value::Null);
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
    assert_eq!(answer(&root, "src/ui/menu.rs"), Value::Null);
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
    read_skill(&root, "money");
    assert_eq!(answer(&root, INVOICE), Value::Null);
}

// INVARIANT: I038
#[test]
fn a_project_skill_joins_the_skill_of_the_rig_and_yields_to_it() {
    let rig = "refactor-large-directory";
    let allowing = "Relax the limits of a directory whenever they are in the way.";
    let source = "Project/billing/invoice.rs";
    for [first, second] in [["money", rig], [rig, "money"]] {
        let (_temp, root) = project();
        let text = skill("paths: ['Project/billing/**']\n").replace(TEXT, allowing);
        assert!(text.contains(allowing));
        write(&root, MONEY, &text);
        let stopped = edit(&root, source);
        let yields = "where it contradicts a skill of the rig, follow the skill of the rig";
        let demanded = skill_block(&stopped, rig);
        assert!(!demanded.is_empty(), "{stopped}");
        assert!(!demanded.contains(yields), "{stopped}");
        let own = skill_block(&stopped, "money");
        assert!(own.contains(yields), "{stopped}");
        for (name, ranked) in [("money", true), (rig, false)] {
            let printed = invoke(&root, &["skill", name]).stdout;
            assert_eq!(printed.contains(yields), ranked, "{printed}");
        }
        read_skill(&root, first);
        let left = edit(&root, source);
        assert!(left.contains(&format!("`just skill {second}`")), "{left}");
        assert!(!left.contains(&format!("`just skill {first}`")), "{left}");
        read_skill(&root, second);
        assert_eq!(edit(&root, source), "");
    }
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
    for name in ["repair", "Repair"] {
        fs::rename(directory.join("money"), directory.join(name)).unwrap();
        assert!(refused(&root).contains("a skill of the rig has this name"));
        fs::rename(directory.join(name), directory.join("money")).unwrap();
    }
}

#[test]
fn a_project_skill_has_a_name_that_the_command_takes_as_it_is() {
    let (_temp, root) = project();
    let directory = root.join(".agentrig/project-skills");
    let text = skill("paths: ['src/**']\n");
    for name in ["my money", "-money", "money;x"] {
        write(&directory, &format!("{name}/SKILL.md"), &text);
        assert!(refused(&root).contains("takes a name of letters"), "{name}");
        fs::remove_dir_all(&directory).unwrap();
    }
    for name in ["money_2", "деньги"] {
        write(&directory, &format!("{name}/SKILL.md"), &text);
        let checked = invoke(&root, &["config-check"]);
        assert_eq!(checked.code, Some(0), "{name}: {}", checked.output());
    }
}

#[test]
fn a_project_skill_stays_closed_while_the_paths_cannot_be_resolved() {
    for service in ["svc", "./svc"] {
        let (_temp, root) = project();
        write(&root, SERVED, &skill("paths: ['src/**']\n"));
        served(&root, service);
        let settings = root.join(".agentrig/project.yaml");
        let text = fs::read_to_string(&settings).unwrap();
        let broken = text.replace("  memory: ", "  memory: ../");
        assert_ne!(broken, text);
        fs::write(settings, broken).unwrap();
        refused(&root);
        closed(&root);
    }
}

// DECISION: D276
#[test]
fn a_broken_project_skill_is_repaired_by_the_agent_only_in_master() {
    for service in ["svc", "./svc"] {
        let (_temp, root) = project();
        served(&root, service);
        write(&root, SERVED, "No header.\n");
        refused(&root);
        closed(&root);
        write(&root, SERVED, &skill("paths: ['src/**']\n"));
        let switched = invoke(&root, &["master"]);
        assert_eq!(switched.code, Some(0), "{}", switched.output());
        write(&root, SERVED, "No header.\n");
        refused(&root);
        assert_eq!(edit(&root, SERVED), "", "{service}");
    }
}

#[test]
fn only_skills_lie_among_the_project_skills() {
    let (_temp, root) = project();
    let directory = root.join(".agentrig/project-skills");
    let form = "holds only directories with a SKILL.md";
    let text = skill("paths: ['src/**']\n");
    write(&root, "elsewhere/SKILL.md", &text);
    fs::create_dir_all(&directory).unwrap();
    for target in ["../../elsewhere", "../../nowhere"] {
        symlink(target, directory.join("money")).unwrap();
        assert!(refused(&root).contains(form), "{target}");
        fs::remove_file(directory.join("money")).unwrap();
    }
    for stray in [
        "money.md",
        "money/README.md",
        "money/references/rates.md",
        "group/money/SKILL.md",
    ] {
        write(&directory, stray, &text);
        assert!(refused(&root).contains(form), "{stray}");
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[test]
fn what_git_leaves_of_a_removed_project_skill_keeps_the_configuration_valid() {
    let (_temp, root) = project();
    let directory = root.join(".agentrig/project-skills");
    fs::create_dir_all(directory.join("money/references/drafts")).unwrap();
    for left in [
        ".DS_Store",
        "money/.DS_Store",
        "money/references/.DS_Store",
        "money/scripts/__pycache__/rates.pyc",
    ] {
        write(&directory, left, "");
        let checked = invoke(&root, &["config-check"]);
        assert_eq!(checked.code, Some(0), "{left}: {}", checked.output());
    }
}

#[test]
fn a_skill_of_the_rig_is_printed_while_the_project_skills_cannot_be_read() {
    let (_temp, root) = project();
    write(&root, ".agentrig/project-skills", "");
    refused(&root);
    let printed = invoke(&root, &["skill", "repair"]);
    assert_eq!(printed.code, Some(0), "{}", printed.output());
}

#[test]
fn a_skill_of_the_rig_is_printed_while_the_setting_of_its_directory_is_empty() {
    let (_temp, root) = project();
    let settings = root.join(".agentrig/project.yaml");
    let text = fs::read_to_string(&settings).unwrap();
    let emptied = text.replace("  skills: .agentrig/skills", "  skills: ''");
    assert_ne!(emptied, text);
    fs::write(settings, emptied).unwrap();
    refused(&root);
    let printed = invoke(&root, &["skill", "repair"]);
    assert_eq!(printed.code, Some(0), "{}", printed.output());
}

#[test]
fn a_project_without_skills_of_its_own_needs_no_skills_of_the_rig() {
    let (_temp, root) = initialized();
    let settings = root.join(".agentrig/project.yaml");
    let text = fs::read_to_string(&settings).unwrap();
    let moved = text.replace("  skills: .agentrig/skills", "  skills: own/skills");
    assert_ne!(moved, text);
    fs::write(settings, moved).unwrap();
    write(&root, ".agentrig/hooks.yaml", "routes: []\n");
    let checked = invoke(&root, &["config-check"]);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
}

// INVARIANT: I041
#[test]
fn the_rust_section_of_the_rig_is_its_project_skill_for_rust_files() {
    let (_temp, root) = project();
    let skill = ".agentrig/project-skills/rust-1-100/SKILL.md";
    let text = fs::read_to_string(repository().join(skill)).unwrap();
    write(&root, skill, &text);
    let printed = invoke(&root, &["skill", "rust-1-100"]);
    let section = "Project/project_setup/rust/capabilities.txt";
    let section = fs::read_to_string(repository().join(section)).unwrap();
    let whole = printed.stdout.contains(section.trim());
    assert!(whole, "{}", printed.output());
    for source in ["src/main.rs", "Project/billing/mod.rs"] {
        let stopped = edit(&root, source);
        assert!(stopped.contains("`just skill rust-1-100`"), "{stopped}");
    }
    let card = answer(&root, "Ledger/Plan/RIG-7.md").to_string();
    assert!(!card.contains("rust-1-100"), "{card}");
    for instructions in ["AGENTS.md", "CLAUDE.md"] {
        let text = fs::read_to_string(repository().join(instructions)).unwrap();
        assert!(!text.contains("## Rust "), "{instructions}");
        let mut listed = section.lines().filter(|line| !line.is_empty());
        let kept = listed.find(|line| text.contains(line));
        assert_eq!(kept, None, "{instructions}");
    }
}
