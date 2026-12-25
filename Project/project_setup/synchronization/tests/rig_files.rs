use crate::settings_model::project_model::VERSION;
use crate::tests::{initialized, invoke, synchronize};
use std::{fs, os::unix::fs::symlink, path::Path};

const REPAIR: &str = ".agentrig/skills/repair/SKILL.md";
const UNROUTED: &str = ".agentrig/skills/testing-discipline";
const OWN: &str = ".agentrig/skills/project-own/SKILL.md";
const MOD: &str = ".agentrig/mods/self-compact/hooks/hooks.json";
const LINK: &str = ".claude/skills";
const PROJECT_TEXT: [&str; 2] = ["AGENTS.md", "Ledger/NorthStar.md"];

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

fn overwrite(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn extend(root: &Path, path: &str, line: &str) -> String {
    let text = read(root, path) + line;
    overwrite(root, path, &text);
    text
}

#[test]
fn sync_brings_the_rig_skills_and_mods_and_leaves_what_the_project_wrote() {
    let (_temp, root) = initialized();
    let added = format!("{UNROUTED}/SKILL.md");
    let supplied = [REPAIR, &added, MOD].map(|path| (path.to_owned(), read(&root, path)));
    extend(&root, REPAIR, "edited by the project\n");
    overwrite(&root, MOD, "{}\n");
    fs::remove_dir_all(root.join(UNROUTED)).unwrap();
    overwrite(&root, OWN, "a project skill\n");
    for path in PROJECT_TEXT {
        overwrite(&root, path, "written by the project\n");
    }
    fs::remove_file(root.join(LINK)).unwrap();
    let synced = synchronize(&root);
    for (path, source) in supplied {
        assert!(synced.contains(&format!("updated {path}\n")), "{synced}");
        assert_eq!(read(&root, &path), source, "{path}");
    }
    assert!(synced.contains(&format!("linked {LINK}\n")), "{synced}");
    let linked = format!("{LINK}/repair/SKILL.md");
    assert_eq!(read(&root, &linked), read(&root, REPAIR));
    assert_eq!(read(&root, OWN), "a project skill\n");
    for path in PROJECT_TEXT {
        assert_eq!(read(&root, path), "written by the project\n", "{path}");
    }
}

// DECISION: D298
// INVARIANT: I040
#[test]
fn a_new_project_has_no_project_skills_and_sync_keeps_those_it_gets() {
    for language in ["python", "rust"] {
        let temp = tempfile::tempdir().unwrap();
        let args = ["init", "--key", "RIG", "--language", language];
        let created = invoke(temp.path(), &args);
        assert_eq!(created.code, Some(0), "{}", created.output());
        let made = temp.path().join(".agentrig/project-skills").exists();
        assert!(!made, "{language}");
    }
    let (_temp, root) = initialized();
    let directory = root.join(".agentrig/project-skills");
    let written = invoke(&root, &["run", "write", "--", "touch", "note"]);
    assert_eq!(written.code, Some(0), "{}", written.output());
    assert!(!directory.exists());
    let money = ".agentrig/project-skills/money/SKILL.md";
    let text = "---\nname: money\ndescription: Rules for money.\npaths: ['src/billing/**']\n---\n";
    overwrite(&root, money, text);
    let project = ".agentrig/project.yaml";
    let current = read(&root, project);
    let older = current.replace(&format!("runtime: {VERSION}\n"), "runtime: 0.0.1\n");
    assert_ne!(older, current);
    overwrite(&root, project, &older);
    extend(&root, REPAIR, "an older rig wrote this\n");
    let hooks = read(&root, ".agentrig/hooks.yaml");
    let synced = synchronize(&root);
    for renewed in [REPAIR, project] {
        assert!(synced.contains(&format!("updated {renewed}\n")), "{synced}");
    }
    assert_eq!(read(&root, money), text);
    assert_eq!(read(&root, ".agentrig/hooks.yaml"), hooks);
    let checked = invoke(&root, &["config-check"]);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
    let skills = fs::read_dir(directory).unwrap().count();
    assert_eq!(skills, 1);
}

#[test]
fn sync_refuses_a_rig_skill_whose_name_a_project_skill_has_before_it_writes() {
    let (_temp, root) = initialized();
    fs::remove_dir_all(root.join(UNROUTED)).unwrap();
    let own = ".agentrig/project-skills/testing-discipline/SKILL.md";
    let text = "---\nname: testing-discipline\ndescription: Tests.\npaths: ['src/**']\n---\n";
    overwrite(&root, own, text);
    let edited = extend(&root, REPAIR, "an older rig wrote this\n");
    let refused = invoke(&root, &["sync"]);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    let reason = "a skill of the rig has this name";
    assert!(refused.stderr.contains(reason), "{}", refused.output());
    assert_eq!(read(&root, REPAIR), edited);
    assert!(!root.join(UNROUTED).exists());
}

#[test]
fn sync_leaves_a_link_the_project_replaced_and_skills_it_keeps_elsewhere() {
    let (_temp, root) = initialized();
    fs::remove_file(root.join(LINK)).unwrap();
    fs::create_dir_all(root.join(LINK)).unwrap();
    fs::rename(root.join(".agentrig/skills"), root.join("sources")).unwrap();
    symlink("../sources", root.join(".agentrig/skills")).unwrap();
    let kept = extend(&root, REPAIR, "the project keeps this source\n");
    let synced = synchronize(&root);
    assert!(
        synced.contains(".agentrig/skills is a symbolic link"),
        "{synced}"
    );
    assert_eq!(read(&root, REPAIR), kept);
    assert!(!root.join(LINK).symlink_metadata().unwrap().is_symlink());
}
