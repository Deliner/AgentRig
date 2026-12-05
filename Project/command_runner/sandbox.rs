// DECISION: D034
use super::jobs::{Capture, Job};
use crate::project_config::Access;
use crate::shared::fs_with_context::canonicalize as canonical;
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeSet,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

#[derive(Clone, Copy)]
pub struct Sandboxing<'a> {
    pub access: Access,
    pub capture: Capture,
    pub cargo_target: Option<&'a Path>,
    pub rustflags: &'a [String],
    // DECISION: D252
    pub denied: &'a [PathBuf],
}
// DECISION: D204
pub const CATALOG_ROOT: &str = "WORKER_CATALOG_ROOT";
// DECISION: D204
pub fn catalog_run(root: &Path) -> Result<bool> {
    let Some(marked) = std::env::var_os(CATALOG_ROOT) else {
        return Ok(false);
    };
    Ok(Path::new(&marked) == canonical(root)?)
}
// DECISION: D203
// DECISION: D252
enum Confinement<'a> {
    Reading,
    Writing { denied: &'a [PathBuf] },
}
// DECISION: D252
fn ancestors<'a>(root: &Path, denied: &'a [PathBuf]) -> BTreeSet<&'a Path> {
    denied
        .iter()
        .flat_map(|path| path.ancestors().skip(1))
        .filter(|ancestor| *ancestor != root && ancestor.starts_with(root))
        .collect()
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
    let command = match options.access {
        Access::ReadOnly => sandbox(root, argv, &scratch, &Confinement::Reading)?,
        Access::Project => {
            let denied = options.denied;
            sandbox(root, argv, &scratch, &Confinement::Writing { denied })?
        }
        Access::Unconfined => direct(argv)?,
    };
    launch(command, root, options, job)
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
    // DECISION: D204
    command.env(CATALOG_ROOT, canonical(root)?);
    compile_with(&mut command, options.rustflags);
    // DECISION: D160
    if let Some(target) = options.cargo_target {
        command.env("CARGO_TARGET_DIR", target);
    }
    super::jobs::execute(&mut command, options.capture, job)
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
#[cfg(target_os = "linux")]
fn sandbox(
    root: &Path,
    argv: &[String],
    _scratch: &TempDir,
    confinement: &Confinement,
) -> Result<Command> {
    let mut command = Command::new("bwrap");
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
    match confinement {
        Confinement::Reading => {}
        Confinement::Writing { denied } => {
            command.arg("--bind").arg(root).arg(root);
            // DECISION: D252
            let root = canonical(root)?;
            for ancestor in ancestors(&root, denied) {
                command.arg("--bind").arg(ancestor).arg(ancestor);
            }
            for path in *denied {
                command.arg("--ro-bind").arg(path).arg(path);
            }
        }
    }
    command.arg("--chdir").arg(root).arg("--").args(argv);
    Ok(command)
}

// DECISION: D203
#[cfg(target_os = "macos")]
fn sandbox(
    root: &Path,
    argv: &[String],
    scratch: &TempDir,
    confinement: &Confinement,
) -> Result<Command> {
    let scratch = canonical(scratch.path())?;
    let subpath = |path: &Path| format!(" (subpath {})", quoted(&path.to_string_lossy()));
    let (writable, refused) = match confinement {
        Confinement::Reading => (subpath(&scratch), String::new()),
        Confinement::Writing { denied } => {
            let root = canonical(root)?;
            (subpath(&scratch) + &subpath(&root), refusal(&root, denied))
        }
    };
    let profile = format!(
        "(version 1)(allow default)(deny network*)(deny file-write*)(deny appleevent-send)(deny lsopen)\
         (allow file-write* (literal \"/dev/null\") (literal \"/dev/zero\") \
         (literal \"/dev/dtracehelper\") (regex #\"^/dev/tty\") (regex #\"^/dev/fd/\"){writable}){refused}"
    );
    let mut command = Command::new("/usr/bin/sandbox-exec");
    command
        .arg("-p")
        .arg(profile)
        .arg("--")
        .args(argv)
        .env("TMPDIR", &scratch);
    Ok(command)
}

// DECISION: D252
#[cfg(target_os = "macos")]
fn refusal(root: &Path, denied: &[PathBuf]) -> String {
    let nothing = denied.is_empty();
    if nothing {
        return String::new();
    }
    let named =
        |filter: &str, path: &Path| format!(" ({filter} {})", quoted(&path.to_string_lossy()));
    let paths = denied.iter().map(|path| named("subpath", path));
    let moved = ancestors(root, denied);
    let moved = moved.iter().map(|path| named("literal", path));
    let filters: String = paths.chain(moved).collect();
    format!("(deny file-write*{filters})")
}

#[cfg(target_os = "macos")]
fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}
