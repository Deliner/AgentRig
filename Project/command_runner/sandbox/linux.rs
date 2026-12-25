use super::confinement::{Confinement, Listed, Network, ancestors, standing};
use crate::system_access::fs_with_context::canonicalize as canonical;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

// DECISION: D203
pub(super) fn sandbox(
    root: &Path,
    argv: &[String],
    scratch: &TempDir,
    confinement: &Confinement,
) -> Result<Command> {
    let mut command = Command::new("bwrap");
    match confinement {
        Confinement::Listed(listed) => bind_listed(&mut command, scratch, listed)?,
        Confinement::Reading => isolate(&mut command, root),
        Confinement::Writing { denied } => {
            isolate(&mut command, root);
            command.arg("--bind").arg(root).arg(root);
            // DECISION: D288
            refuse(&mut command, &canonical(root)?, denied);
        }
        // DECISION: D254
        Confinement::Barring { project, denied } => {
            command.args(["--bind", "/", "/", "--dev-bind", "/dev", "/dev"]);
            command.arg("--die-with-parent");
            let project = canonical(project)?;
            for path in standing(&project) {
                command.arg("--bind").arg(path).arg(path);
            }
            refuse(&mut command, &project, denied);
        }
    }
    command.arg("--chdir").arg(root).arg("--").args(argv);
    Ok(command)
}

fn isolate(command: &mut Command, root: &Path) {
    command.args([
        "--ro-bind",
        "/",
        "/",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--unshare-all",
        "--die-with-parent",
    ]);
    let outside_tmp = !root.starts_with("/tmp");
    if outside_tmp {
        command.args(["--tmpfs", "/tmp"]);
    }
}

fn bind_listed(command: &mut Command, scratch: &TempDir, listed: &Listed<'_>) -> Result<()> {
    let project = canonical(listed.project)?;
    match listed.network {
        Network::Cut => isolate(command, &project),
        Network::Open => {
            command.args(["--ro-bind", "/", "/", "--dev-bind", "/dev", "/dev"]);
            command.arg("--die-with-parent");
        }
    }
    let scratch = canonical(scratch.path())?;
    for path in listed.writable.iter().chain([&scratch]) {
        command.arg("--bind").arg(path).arg(path);
    }
    command.arg("--setenv").arg("TMPDIR").arg(&scratch);
    refuse(command, &project, listed.denied);
    Ok(())
}

// DECISION: D288
fn refuse(command: &mut Command, root: &Path, denied: &[PathBuf]) {
    for ancestor in ancestors(root, denied)
        .into_iter()
        .filter(|path| bindable(path))
    {
        command.arg("--bind").arg(ancestor).arg(ancestor);
    }
    for path in denied.iter().filter_map(|path| barrier(root, path)) {
        command.arg("--ro-bind").arg(path).arg(path);
    }
}

// DECISION: D288
fn barrier<'a>(root: &Path, path: &'a Path) -> Option<&'a Path> {
    let mut below_the_root = path.ancestors().take_while(|found| *found != root);
    below_the_root.find(|found| bindable(found))
}

fn bindable(path: &Path) -> bool {
    path.exists() && !path.is_symlink()
}
