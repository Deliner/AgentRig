// DECISION: D262
mod registrations;
mod rig_files;
mod settings;

use crate::shared::testing::tests::{
    Run, configure, describe_state, edit_yaml, git, hermetic, initialized, invoke, run, synchronize,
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

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

#[test]
fn sync_gives_a_declared_command_its_recipe_and_takes_it_back() {
    let (_temp, root) = initialized();
    assert_eq!(
        synchronize(&root),
        "the generated files match the configuration\n"
    );
    let before = read(&root, PROJECT);
    configure(&root, "commands", INSTALL);
    assert_eq!(synchronize(&root), format!("updated {PROJECT}\n"));
    let installed = just(&root, &["install-note9"]);
    assert_eq!(installed.stdout, "installed\n", "{}", installed.output());
    edit_yaml(
        &root.join(".agentrig/commands.yaml"),
        |commands: &mut Mapping| {
            commands.remove("install-note9");
        },
    );
    synchronize(&root);
    assert_eq!(read(&root, PROJECT), before);
}

#[test]
fn sync_restores_rig_recipes_and_leaves_project_recipes() {
    let (_temp, root) = initialized();
    configure(&root, "commands", INSTALL);
    synchronize(&root);
    let project = read(&root, PROJECT);
    let jobs = read(&root, JOBS);
    fs::remove_file(root.join(JOBS)).unwrap();
    assert_eq!(synchronize(&root), format!("updated {JOBS}\n"));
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

#[test]
fn sync_registers_the_git_hooks_of_a_clone_and_refuses_foreign_ones_before_writing() {
    let (_temp, root) = initialized();
    git(&root, &["config", "--unset", "core.hooksPath"]);
    let synced = synchronize(&root);
    assert!(
        synced.contains("registered the Git hooks of .agentrig/hooks\n"),
        "{synced}"
    );
    let registered = git(&root, &["config", "core.hooksPath"]);
    assert_eq!(registered, ".agentrig/hooks");
    git(&root, &["config", "core.hooksPath", "own-hooks"]);
    fs::remove_file(root.join(JOBS)).unwrap();
    let refused = invoke(&root, &["sync"]);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    assert!(
        refused.stderr.contains("core.hooksPath=own-hooks"),
        "{}",
        refused.output()
    );
    assert!(!root.join(JOBS).exists());
}

fn guarded(root: &Path) -> Run {
    let approved = invoke(root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    git(root, &["add", "."]);
    invoke(root, &["guard-commit"])
}

fn refused(root: &Path, path: &str) {
    let refused = guarded(root);
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    let named = format!("staged {path} differs");
    assert!(refused.stderr.contains(&named), "{}", refused.output());
    assert!(
        refused.stderr.contains("`just sync`"),
        "{}",
        refused.output()
    );
}

// DECISION: D264
#[test]
fn a_commit_whose_just_files_differ_from_the_configuration_is_refused() {
    let (_temp, root) = initialized();
    git(&root, &["switch", "-qc", "feature/RIG-1-drift"]);
    describe_state(&root, "A test VAC.");
    configure(&root, "commands", INSTALL);
    refused(&root, PROJECT);
    synchronize(&root);
    let accepted = guarded(&root);
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    fs::write(
        root.join(JOBS),
        read(&root, JOBS) + "\nby-hand:\n    @true\n",
    )
    .unwrap();
    refused(&root, JOBS);
}

// DECISION: D263
#[test]
fn the_installer_recipe_runs_without_an_installed_runtime() {
    let (_temp, root) = initialized();
    configure(&root, "commands", INSTALL);
    edit_yaml(&root.join(".agentrig/git.yaml"), |git: &mut Mapping| {
        git.insert("install".into(), "install-note9".into());
    });
    synchronize(&root);
    fs::remove_dir_all(root.join(".agentrig/bin")).unwrap();
    let installed = just(&root, &["install-note9"]);
    assert_eq!(installed.stdout, "installed\n", "{}", installed.output());
}

#[test]
fn an_unconfigured_rig_command_names_where_to_declare_it() {
    let (_temp, root) = initialized();
    edit_yaml(
        &root.join(".agentrig/commands.yaml"),
        |commands: &mut Mapping| {
            commands.remove("test");
        },
    );
    edit_yaml(
        &root.join(".agentrig/checks.yaml"),
        |checks: &mut Vec<Mapping>| {
            checks.retain(|check| check.get("command").is_none_or(|command| command != "test"));
        },
    );
    for name in ["build", "test"] {
        let ran = just(&root, &[name]);
        assert_ne!(ran.code, Some(0), "{}", ran.output());
        let explained = format!(
            "this project configures no `{name}` command; declare under `{name}` in .agentrig/commands.yaml"
        );
        assert!(ran.stderr.contains(&explained), "{}", ran.output());
    }
}

#[test]
fn build_and_test_run_what_the_project_configures() {
    let (_temp, root) = initialized();
    let configured = "build:\n  purpose: Build\n  argv: [echo, built]\ntest:\n  purpose: Test\n  argv: [echo, tested]\n";
    configure(&root, "commands", configured);
    for (name, printed) in [("build", "built\n"), ("test", "tested\n")] {
        let ran = just(&root, &[name]);
        assert_eq!(ran.stdout, printed, "{}", ran.output());
    }
}
