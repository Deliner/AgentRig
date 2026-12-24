use super::{Run, commit_identity, git, hermetic, invoke, repository, run, search_path, write};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

const REVISION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const LAUNCHER_ENVIRONMENT: [&str; 2] = ["WORKER_BINARY", "WORKER_SOURCE_ROOT"];
// DECISION: D173
const RESOURCES: [&str; 7] = [
    "cli_dispatch/main.rs",
    "clippy.toml",
    "project_setup/mods/self-compact/hooks/register.ts",
    "structural_lint/source_parsers/tree-sitter-rust/src/parser.c",
    "system_access/architecture.yaml",
    "project_setup/skills/repair/SKILL.md",
    "../rust-toolchain.toml",
];
const FAKE_CARGO: &str = r#"#!/bin/sh
while [ "$#" -gt 0 ]; do
  case "$1" in
    --manifest-path) manifest=$2; shift ;;
    --target-dir) target=$2; shift ;;
  esac
  shift
done
mkdir -p "$target/release"
printf '#!/bin/sh\necho %s\n' "$(cat "${manifest%/*}/RESOURCE")" > "$target/release/agentrig"
chmod +x "$target/release/agentrig"
echo build >> "$target/builds"
"#;
const COMPILE: &str = "mkdir -p \"$target/release\"\n";
const EDIT: &str = r#"mkdir -p "$target/release"
if [ ! -e "$target/builds" ]; then printf TWO > "${manifest%/*}/RESOURCE"; fi
"#;
const RESTORE: &str = "printf ONE > \"${manifest%/*}/RESOURCE\"\n";

struct Candidate {
    root: PathBuf,
    build: PathBuf,
    payload: PathBuf,
}

impl Candidate {
    fn compiled_by(temp: &Path, cargo: &str, resource: &str) -> Self {
        let root = temp.canonicalize().unwrap();
        let build = launcher(&root, "build");
        let payload = root.join("Project").join(resource);
        fs::create_dir_all(payload.parent().unwrap()).unwrap();
        fs::write(root.join("Project/Cargo.toml"), "manifest").unwrap();
        fs::write(root.join("rust-toolchain.toml"), "toolchain").unwrap();
        fs::write(&payload, "ONE").unwrap();
        let program = root.join("bin/cargo");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, cargo.replace("RESOURCE", resource)).unwrap();
        fs::set_permissions(&program, fs::metadata(&build).unwrap().permissions()).unwrap();
        Self {
            root,
            build,
            payload,
        }
    }

    fn output(&self) -> String {
        let mut command = development(&self.build);
        command
            .env("PATH", search_path(self.root.join("bin")))
            .env("CARGO_TARGET_DIR", self.root.join("target"));
        let result = run(&mut command, "");
        assert_eq!(result.code, Some(0), "{}", result.output());
        result.stdout.trim().to_owned()
    }

    fn builds(&self) -> String {
        fs::read_to_string(self.root.join("target/builds")).unwrap()
    }
}

fn launcher(root: &Path, name: &str) -> PathBuf {
    let copy = root.join("tooling/worker").join(name);
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    fs::copy(repository().join("tooling/worker").join(name), &copy).unwrap();
    copy
}

fn development(program: &Path) -> Command {
    let mut command = hermetic(program);
    for key in LAUNCHER_ENVIRONMENT {
        command.env_remove(key);
    }
    command
}

fn development_tree(temp: &Path) -> PathBuf {
    let root = temp.canonicalize().unwrap();
    for name in ["run", "build"] {
        launcher(&root, name);
    }
    write(
        &root,
        "tooling/distribution/stable.txt",
        &format!("{REVISION}\n"),
    );
    let toolchain = root.join("rust-toolchain.toml");
    fs::copy(repository().join("rust-toolchain.toml"), toolchain).unwrap();
    fs::create_dir_all(root.join("Project")).unwrap();
    let manifest = root.join("Project/Cargo.toml");
    fs::write(manifest, "deliberately invalid manifest\n").unwrap();
    root
}

fn launch(root: &Path, name: &str, args: &[&str], input: &str) -> Run {
    let program = root.join("tooling/worker").join(name);
    run(development(&program).args(args).current_dir(root), input)
}

fn installed_binary(installed: &Path) -> PathBuf {
    let versions = fs::read_dir(installed.join(".agentrig/bin")).unwrap();
    let binaries: Vec<PathBuf> = versions
        .map(|entry| entry.unwrap().path().join("agentrig"))
        .filter(|path| path.is_file())
        .collect();
    assert_eq!(binaries.len(), 1, "{binaries:?}");
    binaries[0].clone()
}

#[test]
fn candidate_build_rebuilds_changed_content_even_with_an_old_mtime() {
    for resource in RESOURCES {
        let temp = tempfile::tempdir().unwrap();
        let candidate = Candidate::compiled_by(temp.path(), FAKE_CARGO, resource);
        let payload = &candidate.payload;
        let written = fs::metadata(payload).unwrap().modified().unwrap();
        let mut outputs = Vec::new();
        for value in ["ONE", "ONE", "TWO"] {
            let changed = fs::read_to_string(payload).unwrap() != value;
            if changed {
                fs::write(payload, value).unwrap();
                let file = fs::File::options().write(true).open(payload).unwrap();
                file.set_modified(written).unwrap();
            }
            outputs.push(candidate.output());
        }
        assert_eq!(outputs, ["ONE", "ONE", "TWO"], "{resource}");
        assert_eq!(candidate.builds(), "build\nbuild\n", "{resource}");
    }
}

#[test]
fn a_candidate_built_while_its_source_was_edited_and_restored_is_built_again() {
    let temp = tempfile::tempdir().unwrap();
    let edited = FAKE_CARGO.replace(COMPILE, EDIT) + RESTORE;
    let candidate = Candidate::compiled_by(temp.path(), &edited, RESOURCES[0]);
    assert_eq!(candidate.output(), "TWO");
    assert_eq!(fs::read_to_string(&candidate.payload).unwrap(), "ONE");
    assert_eq!(candidate.output(), "ONE");
}

#[test]
fn stable_runtime_survives_a_candidate_build_failure() {
    let temp = tempfile::tempdir().unwrap();
    let root = development_tree(temp.path());
    let installed = root.join(".cache/development").join(REVISION);
    fs::create_dir_all(&installed).unwrap();
    let init = invoke(&installed, &["init", "--key", "RIG"]);
    assert_eq!(init.code, Some(0), "{}", init.output());
    let binary = installed_binary(&installed);
    let before = fs::read(&binary).unwrap();
    let candidate = launch(&root, "build", &["--version"], "");
    assert_ne!(candidate.code, Some(0), "{}", candidate.output());
    assert!(
        candidate.stderr.contains("Cargo.toml"),
        "{}",
        candidate.output()
    );
    let installed_root = installed.to_str().unwrap();
    for args in [
        &["--version"][..],
        &["config-check", "--root", installed_root],
    ] {
        let result = launch(&root, "run", args, "");
        assert_eq!(result.code, Some(0), "{args:?}: {}", result.output());
    }
    let event = r#"{"hook_event_name":"SessionStart"}"#;
    let args = ["hook", "--root", installed_root, "--agent", "codex"];
    let hook = launch(&root, "run", &args, event);
    assert_eq!(hook.code, Some(0), "{}", hook.output());
    assert!(
        hook.stdout.contains("complexity-discipline"),
        "{}",
        hook.stdout
    );
    assert_eq!(fs::read(&binary).unwrap(), before);
}

// DECISION: D218
#[test]
fn bootstrap_installs_a_revision_without_pinning_it() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let distribution = root.join("tooling/distribution");
    fs::create_dir_all(&distribution).unwrap();
    let script = distribution.join("bootstrap.sh");
    let source = repository().join("tooling/distribution/bootstrap.sh");
    fs::copy(source, &script).unwrap();
    git(&root, &["init", "-q"]);
    commit_identity(&root);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "base"]);
    let base = git(&root, &["rev-parse", "HEAD"]);
    let pin = distribution.join("stable.txt");
    fs::write(&pin, format!("{base}\n")).unwrap();
    git(&root, &["commit", "-q", "--allow-empty", "-m", "head"]);
    let head = git(&root, &["rev-parse", "HEAD"]);
    let bootstrap = |revision: &str| {
        let mut command = hermetic("bash");
        run(command.arg(&script).arg(revision).current_dir(&root), "")
    };
    let unbuildable = bootstrap("HEAD");
    assert_ne!(unbuildable.code, Some(0), "{}", unbuildable.output());
    assert_eq!(fs::read_to_string(&pin).unwrap(), format!("{base}\n"));
    let installed = root.join(".cache/development").join(&head);
    let binary = installed.join(".agentrig/bin/agentrig");
    fs::create_dir_all(binary.parent().unwrap()).unwrap();
    fs::write(&binary, "#!/bin/sh\necho installed\n").unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let installs = bootstrap("HEAD");
    assert_eq!(installs.code, Some(0), "{}", installs.output());
    assert!(installs.stdout.contains("installed"), "{}", installs.stdout);
    assert_eq!(fs::read_to_string(&pin).unwrap(), format!("{base}\n"));
}

#[test]
fn missing_stable_runtime_never_builds_the_candidate() {
    let temp = tempfile::tempdir().unwrap();
    let root = development_tree(temp.path());
    let result = launch(&root, "run", &["--version"], "");
    assert_eq!(result.code, Some(2), "{}", result.output());
    assert!(
        result.stderr.contains("just bootstrap"),
        "{}",
        result.stderr
    );
    assert!(!root.join(".cache/worker").exists());
}
