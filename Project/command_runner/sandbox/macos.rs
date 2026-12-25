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

fn isolating(writable: &str) -> String {
    let only = writing_only(writable);
    format!("{only}(deny network*)")
}

fn writing_only(writable: &str) -> String {
    format!(
        "(version 1)(allow default)(deny file-write*)(deny appleevent-send)(deny lsopen)\
         (allow file-write* (literal \"/dev/null\") (literal \"/dev/zero\") \
         (literal \"/dev/dtracehelper\") (regex #\"^/dev/tty\") (regex #\"^/dev/fd/\"){writable})"
    )
}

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
fn immovable(project: &Path) -> String {
    let filters: String = standing(project)
        .into_iter()
        .map(|path| format!(" (literal {})", quoted(&path.to_string_lossy())))
        .collect();
    format!("(deny file-write*{filters})")
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}
