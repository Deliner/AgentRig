use super::confinement::{Confinement, Listed, Network};
use crate::command_runner::jobs::{self, Capture, Interruption, Job};
use crate::settings_model::project_model::Access;
use crate::system_access::fs_with_context::{canonicalize as canonical, create_dir_all};
use anyhow::{Context, Result, ensure};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

#[derive(Clone, Copy)]
pub struct Sandboxing<'a> {
    pub access: Access,
    pub capture: Capture,
    pub interruption: Interruption,
    pub cargo_target: Option<&'a Path>,
    pub rustflags: &'a [String],
    // DECISION: D288
    pub denied: &'a [PathBuf],
    // DECISION: D254
    pub project: &'a Path,
    pub listed: &'a [PathBuf],
}
impl<'a> Sandboxing<'a> {
    pub fn collecting_unconfined(project: &'a Path, rustflags: &'a [String]) -> Self {
        Self {
            access: Access::Unconfined,
            capture: Capture::Collect,
            interruption: Interruption::SetsCode,
            cargo_target: None,
            rustflags,
            denied: &[],
            project,
            listed: &[],
        }
    }
}
const GIT_LOCATION: [&str; 8] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_PREFIX",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
];
// DECISION: D285
pub const CATALOG_ROOT: &str = "WORKER_CATALOG_ROOT";
// DECISION: D285
pub fn catalog_run(root: &Path) -> Result<bool> {
    let Some(marked) = std::env::var_os(CATALOG_ROOT) else {
        return Ok(false);
    };
    Ok(Path::new(&marked) == canonical(root)?)
}
fn listed<'a>(options: Sandboxing<'a>) -> Result<Confinement<'a>> {
    let mut writable = options.listed.to_vec();
    if let Some(target) = options.cargo_target {
        create_dir_all(target)?;
        writable.push(canonical(target)?);
    }
    let network = match options.access {
        Access::Unconfined => Network::Open,
        Access::ReadOnly | Access::Project => Network::Cut,
    };
    Ok(Confinement::Listed(Listed {
        writable,
        network,
        project: options.project,
        denied: options.denied,
    }))
}
// DECISION: D182
pub fn compile_with(command: &mut Command, rustflags: &[String]) {
    command.env("CARGO_ENCODED_RUSTFLAGS", rustflags.join("\u{1f}"));
}
pub fn tracked(
    root: &Path,
    argv: &[String],
    options: Sandboxing<'_>,
    job: Option<&mut Job>,
) -> Result<Output> {
    ensure!(!argv.is_empty(), "command requires an executable");
    let scratch = tempfile::tempdir()?;
    let unlisted = options.listed.is_empty();
    let command = if unlisted {
        by_access(root, argv, &scratch, options)?
    } else {
        sandbox(root, argv, &scratch, &listed(options)?)?
    };
    launch(command, root, options, job)
}
fn by_access(
    root: &Path,
    argv: &[String],
    scratch: &TempDir,
    options: Sandboxing<'_>,
) -> Result<Command> {
    match options.access {
        Access::ReadOnly => sandbox(root, argv, scratch, &Confinement::Reading),
        Access::Project => {
            let denied = options.denied;
            sandbox(root, argv, scratch, &Confinement::Writing { denied })
        }
        Access::Unconfined => unconfined(root, argv, scratch, options),
    }
}
// DECISION: D254
fn unconfined(
    root: &Path,
    argv: &[String],
    scratch: &TempDir,
    options: Sandboxing<'_>,
) -> Result<Command> {
    let Sandboxing {
        project, denied, ..
    } = options;
    let open = denied.is_empty();
    if open {
        return direct(argv);
    }
    sandbox(
        root,
        argv,
        scratch,
        &Confinement::Barring { project, denied },
    )
}
// DECISION: D193
pub fn confined(root: &Path, argv: &[String], options: Sandboxing<'_>) -> Result<Option<Output>> {
    let refused = options.access.read_only() && refuses_writes(root)?;
    if refused {
        return launch(direct(argv)?, root, options, None).map(Some);
    }
    Ok(None)
}
fn refuses_writes(directory: &Path) -> Result<bool> {
    let Err(error) = tempfile::tempfile_in(directory) else {
        return Ok(false);
    };
    // DECISION: D156 variant-equality
    let refused = matches!(
        error.kind(),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
    );
    if refused { Ok(true) } else { Err(error.into()) }
}
fn direct(argv: &[String]) -> Result<Command> {
    let (program, arguments) = argv
        .split_first()
        .context("command requires an executable")?;
    let mut command = Command::new(program);
    command.args(arguments);
    Ok(command)
}
fn launch(
    mut command: Command,
    root: &Path,
    options: Sandboxing<'_>,
    job: Option<&mut Job>,
) -> Result<Output> {
    command.current_dir(root);
    for variable in GIT_LOCATION {
        command.env_remove(variable);
    }
    // DECISION: D285
    command.env(CATALOG_ROOT, canonical(options.project)?);
    compile_with(&mut command, options.rustflags);
    // DECISION: D160
    if let Some(target) = options.cargo_target {
        command.env("CARGO_TARGET_DIR", target);
    }
    jobs::execute(&mut command, options.capture, options.interruption, job)
}
pub fn available() -> bool {
    let probe = tempfile::tempdir().and_then(|scratch| {
        let reading = &Confinement::Reading;
        sandbox(Path::new("/"), &["true".into()], &scratch, reading)
            .map_err(std::io::Error::other)?
            .output()
    });
    probe.is_ok_and(|output| output.status.success())
}

// DECISION: D203
fn sandbox(
    root: &Path,
    argv: &[String],
    scratch: &TempDir,
    confinement: &Confinement,
) -> Result<Command> {
    #[cfg(target_os = "linux")]
    {
        super::linux::sandbox(root, argv, scratch, confinement)
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::sandbox(root, argv, scratch, confinement)
    }
}
