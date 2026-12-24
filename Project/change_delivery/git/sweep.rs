// DECISION: D287
use super::proposal;
use super::removal::{Care, Removal, remove_ignored};
use crate::change_delivery::gate;
use crate::command_runner::jobs;
use crate::project_memory::kept_scratch;
use crate::settings_model::paths::globs;
use crate::settings_model::project_model::{Agent, Context, Mode, kept_values};
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::Repository;
use anyhow::Result;
use globset::GlobSet;
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

pub(super) fn ignored(context: &Context, repository: &Repository<'_>) -> i32 {
    let planned = Plan::of(context, repository);
    let plan = match planned {
        Ok(plan) => plan,
        Err(error) => {
            console::stderr(format!(
                "merge succeeded; ignored files were kept: {error:#}; the next merge retries"
            ));
            return 1;
        }
    };
    let runs = remove_ignored(&plan.runs, &|path| plan.kept.care_in_runs(path));
    let entries = remove_ignored(&plan.entries, &|path| plan.kept.care(path));
    let mut lines = Vec::new();
    let count = runs.removed.len();
    let pruned = count > 0;
    if pruned {
        let jobs = plan.kept.relative(&plan.jobs);
        let bytes: u64 = runs.removed.iter().map(|removed| removed.bytes).sum();
        lines.push(Line {
            name: format!("{jobs}: {count} finished runs"),
            bytes,
        });
    }
    lines.extend(entries.removed.iter().map(|removed| Line {
        name: plan.kept.relative(&removed.path),
        bytes: removed.bytes,
    }));
    freed(&lines);
    plan.kept.remaining([&runs, &entries]);
    failed([runs, entries])
}

struct Plan {
    kept: Kept,
    jobs: PathBuf,
    runs: Vec<PathBuf>,
    entries: Vec<PathBuf>,
}

impl Plan {
    fn of(context: &Context, repository: &Repository<'_>) -> Result<Self> {
        let runtime = fs::relative(&context.root, &context.config.paths.runtime)?;
        let jobs = jobs::directory(&runtime);
        let mut paths = installed(context);
        paths.extend([
            context.root.join(context.git_operation()),
            proposal::mirror(context)?,
            gate::staged_lock(&runtime),
            jobs.clone(),
        ]);
        paths.extend(kept_scratch(context)?);
        let kept = Kept {
            root: context.root.clone(),
            paths,
            revisions: pinned(context, repository)?,
            patterns: globs(&context.config.git.keep)?,
        };
        let entries: Vec<PathBuf> = repository
            .ignored()?
            .iter()
            .map(|entry| context.root.join(entry.trim_suffix('/')))
            .collect();
        Ok(Self {
            kept,
            runs: jobs::finished(&runtime)?,
            jobs,
            entries,
        })
    }
}

fn installed(context: &Context) -> Vec<PathBuf> {
    let paths = &context.config.paths;
    let configured = [&paths.service, &paths.memory, &paths.skills, &paths.lint];
    let listed = &context.config.hooks.protected;
    let protected = context
        .protection
        .closed(Mode::Slave)
        .filter(|closed| !listed.iter().any(|path| closed.path == Path::new(path)));
    kept_values(paths)
        .into_iter()
        .chain(configured.into_iter().cloned())
        .map(PathBuf::from)
        .chain(protected.map(|closed| closed.path.to_owned()))
        .map(|path| context.root.join(path))
        .collect()
}

fn pinned(context: &Context, repository: &Repository<'_>) -> Result<Vec<String>> {
    let Some(pin) = context.protection.pin() else {
        return Ok(Vec::new());
    };
    let committed = |revision: &str| -> Result<String> {
        let pinned = String::from_utf8(repository.read(revision, pin)?)?;
        Ok(pinned.trim().to_owned())
    };
    let mut revisions = vec![committed("HEAD")?];
    let unmerged = repository.run(&[
        "for-each-ref",
        "--format=%(objectname)",
        "--no-merged=HEAD",
        "refs/heads",
    ])?;
    for tip in String::from_utf8(unmerged)?.lines() {
        let tracked = repository.tree(tip)?.contains_key(&*pin.to_string_lossy());
        if tracked {
            revisions.push(committed(tip)?);
        }
    }
    Ok(revisions)
}

struct Kept {
    root: PathBuf,
    paths: Vec<PathBuf>,
    revisions: Vec<String>,
    patterns: GlobSet,
}

impl Kept {
    fn care_in_runs(&self, path: &Path) -> Care {
        let configured = self.configured(path);
        if configured {
            Care::Everything
        } else {
            Care::Nothing
        }
    }

    fn care(&self, path: &Path) -> Care {
        let held = self.holds(path);
        let relative = path.trim_prefix(&self.root);
        let mut directories = Agent::ALL.into_iter().flat_map(Agent::directories);
        let of_an_agent = directories.any(|directory| relative.starts_with(directory));
        match (held, of_an_agent) {
            (true, _) => Care::Everything,
            (false, true) => Care::Files,
            (false, false) => Care::Nothing,
        }
    }

    fn holds(&self, path: &Path) -> bool {
        let installed = |revision: &String| path.file_name() == Some(OsStr::new(revision));
        self.paths.iter().any(|kept| path.starts_with(kept))
            || self.revisions.iter().any(installed)
            || self.configured(path)
    }

    fn configured(&self, path: &Path) -> bool {
        let mut enclosing = path.trim_prefix(&self.root).ancestors();
        enclosing.any(|path| self.patterns.is_match(path))
    }

    fn remaining(&self, removals: [&Removal; 2]) {
        let repositories = removals.iter().flat_map(|removal| &removal.repositories);
        self.name("kept nested repositories and worktrees", repositories);
        let busy = removals.iter().flat_map(|removal| &removal.busy);
        self.name("kept directories whose lock another process holds", busy);
    }

    fn name<'a>(&self, reason: &str, paths: impl Iterator<Item = &'a PathBuf>) {
        let paths: Vec<String> = paths
            .map(|path| format!("  {}", self.relative(path)))
            .collect();
        let any = !paths.is_empty();
        if any {
            console::stdout(format!("{reason}:\n{}", paths.join("\n")));
        }
    }

    fn relative(&self, path: &Path) -> String {
        path.trim_prefix(&self.root).display().to_string()
    }
}

struct Line {
    name: String,
    bytes: u64,
}

fn freed(lines: &[Line]) {
    let any = !lines.is_empty();
    if any {
        let freed = size(lines.iter().map(|line| line.bytes).sum());
        let listed: Vec<String> = lines
            .iter()
            .map(|line| {
                let name = &line.name;
                let bytes = size(line.bytes);
                format!("  {name} ({bytes})")
            })
            .collect();
        let listed = listed.join("\n");
        console::stdout(format!("removed ignored files, freeing {freed}:\n{listed}"));
    }
}

fn failed(removals: [Removal; 2]) -> i32 {
    let failures: Vec<String> = removals
        .into_iter()
        .flat_map(|removal| removal.failures)
        .collect();
    for failure in &failures {
        console::stderr(format!(
            "merge succeeded; could not {failure}; the next merge retries"
        ));
    }
    i32::from(!failures.is_empty())
}

fn size(bytes: u64) -> String {
    const LARGER: [&str; 4] = ["KiB", "MiB", "GiB", "TiB"];
    let mut scale = 1_u64;
    let mut unit = "B";
    for larger in LARGER {
        let below = bytes < scale * 1024;
        if below {
            break;
        }
        scale *= 1024;
        unit = larger;
    }
    let whole_bytes = scale == 1;
    if whole_bytes {
        return format!("{bytes} B");
    }
    let tenths = u128::from(bytes) * 10 / u128::from(scale);
    let whole = tenths / 10;
    let fraction = tenths % 10;
    format!("{whole}.{fraction} {unit}")
}
