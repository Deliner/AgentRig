// DECISION: D262
use crate::shared::testing::tests::{
    Run, configure, edit_yaml, hermetic, initialized, invoke, run,
};
use serde_yaml_ng::Mapping;
use std::{fs, path::Path};

const INSTALL: &str =
    "install-note9:\n  purpose: Install on the phone\n  argv: [echo, installed]\n";
const PROJECT: &str = ".agentrig/just/project.just";
const JOBS: &str = ".agentrig/just/jobs.just";

fn just(root: &Path, args: &[&str]) -> Run {
    run(hermetic("just").args(args).current_dir(root), "")
}

fn synchronized(root: &Path) -> String {
    let synced = invoke(root, &["sync"]);
    assert_eq!(synced.code, Some(0), "{}", synced.output());
    synced.stdout
}

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

#[test]
fn sync_gives_a_declared_command_its_recipe_and_takes_it_back() {
    let (_temp, root) = initialized();
    assert_eq!(
        synchronized(&root),
        "the generated files match the configuration\n"
    );
    let before = read(&root, PROJECT);
    configure(&root, "commands", INSTALL);
    assert_eq!(synchronized(&root), format!("updated {PROJECT}\n"));
    let installed = just(&root, &["install-note9"]);
    assert_eq!(installed.stdout, "installed\n", "{}", installed.output());
    edit_yaml(
        &root.join(".agentrig/commands.yaml"),
        |commands: &mut Mapping| {
            commands.remove("install-note9");
        },
    );
    synchronized(&root);
    assert_eq!(read(&root, PROJECT), before);
}

#[test]
fn sync_restores_rig_recipes_and_leaves_project_recipes() {
    let (_temp, root) = initialized();
    configure(&root, "commands", INSTALL);
    synchronized(&root);
    let project = read(&root, PROJECT);
    let jobs = read(&root, JOBS);
    fs::remove_file(root.join(JOBS)).unwrap();
    assert_eq!(synchronized(&root), format!("updated {JOBS}\n"));
    assert_eq!(read(&root, JOBS), jobs);
    assert_eq!(read(&root, PROJECT), project);
}

#[test]
fn sync_refuses_a_command_it_cannot_give_a_recipe_and_writes_nothing() {
    let refused = [
        ("check", "command check has the name of a rig command"),
        ("9lives", "command 9lives cannot be a just recipe"),
    ];
    for (name, reason) in refused {
        let (_temp, root) = initialized();
        fs::remove_file(root.join(JOBS)).unwrap();
        let project = read(&root, PROJECT);
        let declared = format!("{INSTALL}{name}:\n  purpose: Taken\n  argv: [echo]\n");
        configure(&root, "commands", &declared);
        let synced = invoke(&root, &["sync"]);
        assert_eq!(synced.code, Some(2), "{}", synced.output());
        assert!(synced.stderr.contains(reason), "{}", synced.output());
        assert!(!root.join(JOBS).exists());
        assert_eq!(read(&root, PROJECT), project);
    }
}

// DECISION: D263
#[test]
fn the_installer_recipe_runs_without_an_installed_runtime() {
    let (_temp, root) = initialized();
    configure(&root, "commands", INSTALL);
    edit_yaml(&root.join(".agentrig/git.yaml"), |git: &mut Mapping| {
        git.insert("install".into(), "install-note9".into());
    });
    synchronized(&root);
    fs::remove_dir_all(root.join(".agentrig/bin")).unwrap();
    let installed = just(&root, &["install-note9"]);
    assert_eq!(installed.stdout, "installed\n", "{}", installed.output());
}

#[test]
fn an_unconfigured_rig_command_names_where_to_declare_it() {
    let (_temp, root) = initialized();
    let built = just(&root, &["build"]);
    assert_ne!(built.code, Some(0), "{}", built.output());
    let explained = "this project configures no `build` command; declare under `build` in .agentrig/commands.yaml";
    assert!(built.stderr.contains(explained), "{}", built.output());
}
