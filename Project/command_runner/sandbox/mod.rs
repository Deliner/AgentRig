// DECISION: D034
use crate::command_runner::jobs::{self, Capture, Interruption, Job};
use crate::shared::fs_with_context::{canonicalize as canonical, create_dir_all};
use crate::shared::project_model::Access;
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
// DECISION: D203
// DECISION: D288
// DECISION: D254
enum Confinement<'a> {
    Reading,
    Writing {
        denied: &'a [PathBuf],
    },
    Barring {
        project: &'a Path,
        denied: &'a [PathBuf],
    },
    Listed(Listed<'a>),
}
struct Listed<'a> {
    writable: Vec<PathBuf>,
    network: Network,
    project: &'a Path,
    denied: &'a [PathBuf],
}
#[derive(Clone, Copy)]
enum Network {
    Cut,
    Open,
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
// DECISION: D288
fn ancestors<'a>(root: &Path, denied: &'a [PathBuf]) -> BTreeSet<&'a Path> {
    denied
        .iter()
        .flat_map(|path| path.ancestors().skip(1))
        .filter(|ancestor| *ancestor != root && ancestor.starts_with(root))
        .collect()
}
// DECISION: D254
fn standing(project: &Path) -> Vec<&Path> {
    let below_the_system_root = project.ancestors().filter(|path| path.parent().is_some());
    let mut standing: Vec<&Path> = below_the_system_root.collect();
    standing.reverse();
    standing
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
#[cfg(target_os = "linux")]
fn sandbox(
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
fn barrier<'a>(root: &Path, path: &'a Path) -> Option<&'a Path> {
    let mut below_the_root = path.ancestors().take_while(|found| *found != root);
    below_the_root.find(|found| bindable(found))
}

#[cfg(target_os = "linux")]
fn bindable(path: &Path) -> bool {
    path.exists() && !path.is_symlink()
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
    let profile = match confinement {
        Confinement::Reading => isolating(&subpath(&scratch)),
        Confinement::Writing { denied } => {
            let root = canonical(root)?;
            let writable = subpath(&scratch) + &subpath(&root);
            isolating(&writable) + &refusal(&root, denied)
        }
        // DECISION: D254
        Confinement::Barring { project, denied } => {
            let project = canonical(project)?;
            let refused = refusal(&project, denied) + &immovable(&project);
            format!("(version 1)(allow default)(deny appleevent-send)(deny lsopen){refused}")
        }
        Confinement::Listed(listed) => listing(&subpath(&scratch), listed)?,
    };
    let mut command = Command::new("/usr/bin/sandbox-exec");
    command
        .arg("-p")
        .arg(profile)
        .arg("--")
        .args(argv)
        .env("TMPDIR", &scratch);
    Ok(command)
}

#[cfg(target_os = "macos")]
fn isolating(writable: &str) -> String {
    let only = writing_only(writable);
    format!("{only}(deny network*)")
}

#[cfg(target_os = "macos")]
fn writing_only(writable: &str) -> String {
    format!(
        "(version 1)(allow default)(deny file-write*)(deny appleevent-send)(deny lsopen)\
         (allow file-write* (literal \"/dev/null\") (literal \"/dev/zero\") \
         (literal \"/dev/dtracehelper\") (regex #\"^/dev/tty\") (regex #\"^/dev/fd/\"){writable})"
    )
}

#[cfg(target_os = "macos")]
fn listing(scratch: &str, listed: &Listed<'_>) -> Result<String> {
    let paths = listed.writable.iter();
    let paths: String = paths
        .map(|path| format!(" (subpath {})", quoted(&path.to_string_lossy())))
        .collect();
    let writable = format!("{scratch}{paths}");
    let profile = match listed.network {
        Network::Cut => isolating(&writable),
        Network::Open => writing_only(&writable),
    };
    let refused = refusal(&canonical(listed.project)?, listed.denied);
    Ok(profile + &refused)
}

// DECISION: D288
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

// DECISION: D254
#[cfg(target_os = "macos")]
fn immovable(project: &Path) -> String {
    let filters: String = standing(project)
        .into_iter()
        .map(|path| format!(" (literal {})", quoted(&path.to_string_lossy())))
        .collect();
    format!("(deny file-write*{filters})")
}

#[cfg(target_os = "macos")]
fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}
