// DECISION: D035
use super::affected_checks::AffectedMap;
use super::cargo_tests::{CargoTests, EVERYTHING, Selection, rust_source};
use super::checked_files::{files, included};
use super::test_inputs::{TestInput, test_inputs};
use crate::project_config::settings_load::check_entries;
use crate::settings_model::diagnostics::{guidance::Guidance, rerun_command::rerun};
use crate::settings_model::project_model::{Check, Command, Context};
use crate::structural_lint::languages::python_test_file;
use crate::system_access::console;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

const CHECKS: &str = ".agentrig/checks.yaml";

enum Runner<'a> {
    Cargo(CargoTests<'a>),
    Pytest,
}

enum Program {
    Cargo,
    Pytest,
}

impl Program {
    fn testing(command: &Command) -> Option<Self> {
        let argv = &command.argv;
        let named =
            |arg: &String, name: &str| Path::new(arg).file_name().is_some_and(|file| file == name);
        let pytest = argv.iter().any(|arg| named(arg, "pytest"));
        if pytest {
            return Some(Self::Pytest);
        }
        let cargo = argv.iter().skip_while(|arg| !named(arg, "cargo"));
        let testing = cargo.skip(1).any(|arg| arg == "test");
        testing.then_some(Self::Cargo)
    }
}

impl<'a> Runner<'a> {
    fn infer(root: &'a Path, files: &'a [PathBuf], command: &Command) -> Result<Option<Self>> {
        Program::testing(command)
            .map(|program| match program {
                Program::Cargo => CargoTests::collect(root, files, command).map(Self::Cargo),
                Program::Pytest => Ok(Self::Pytest),
            })
            .transpose()
    }
    fn reads(&self, path: &Path) -> bool {
        match self {
            Self::Cargo(_) => rust_source(path),
            Self::Pytest => path.extension().is_some_and(|extension| extension == "py"),
        }
    }
    fn everything(&self) -> &'static str {
        match self {
            Self::Cargo(_) => EVERYTHING,
            Self::Pytest => ".",
        }
    }
}

struct Mapped<'a> {
    check: &'a Check,
    runner: Runner<'a>,
    cwd: &'a str,
    files: &'a [PathBuf],
    map: AffectedMap<'a>,
}

struct Gap {
    location: String,
    message: String,
}

pub fn reconciled(context: &Context, only: Option<&str>) -> Result<bool> {
    let files = files(context)?;
    let rerun = rerun(&context.caller.root, &["config-check".into()]);
    let mut complete = true;
    for check in context
        .config
        .checks
        .iter()
        .filter(|check| only.is_none_or(|id| check.id == id))
    {
        let mapped = mapped(context, check, &files)?;
        let untested = mapped.as_ref().map(gaps).transpose()?.unwrap_or_default();
        let unseen = unseen(context, check, mapped.as_ref(), &files)?;
        let gaps = misfits(check, &files)?.into_iter().chain(untested);
        for gap in gaps.chain(unseen) {
            complete = false;
            console::stderr(Guidance {
                level: "ERROR",
                id: &check.id,
                location: &gap.location,
                message: &gap.message,
                skill: &context.caller.skill(&context.config.config_skill),
                rerun: &rerun,
            });
        }
    }
    Ok(complete)
}

fn misfits(check: &Check, files: &[PathBuf]) -> Result<Vec<Gap>> {
    let mut misfits = Vec::new();
    for entries in check_entries(check) {
        misfits.extend(entries.faults(files)?.into_iter().map(|message| Gap {
            location: CHECKS.to_owned(),
            message,
        }));
    }
    Ok(misfits)
}

fn unseen(
    context: &Context,
    check: &Check,
    mapped: Option<&Mapped<'_>>,
    files: &[PathBuf],
) -> Result<Vec<Gap>> {
    let command = check
        .command
        .as_ref()
        .and_then(|name| context.config.commands.get(name));
    let runs_tests = command.and_then(Program::testing).is_some();
    let without_tests = !runs_tests && check.affected.is_empty();
    if without_tests {
        return Ok(Vec::new());
    }
    let seen: BTreeSet<&PathBuf> = included(check, files)?.collect();
    let map = AffectedMap::new(check)?;
    let inputs = test_inputs(&context.root, files, &seen)?;
    Ok(inputs
        .iter()
        .filter_map(|input| {
            let included = seen.contains(&input.file);
            let message = if included {
                unselected(input, &map, mapped)
            } else {
                Some("include of this check does not match the file".to_owned())
            }?;
            Some(Gap {
                location: input.file.display().to_string(),
                message: format!(
                    "{} holds the path of this file, but {message}; a change of the file alone would not be tested",
                    input.source.display()
                ),
            })
        })
        .collect())
}

fn unselected(
    input: &TestInput,
    map: &AffectedMap<'_>,
    mapped: Option<&Mapped<'_>>,
) -> Option<String> {
    let selection = Selection {
        expected: map.targets(&input.source),
        actual: map.targets(&input.file)?,
    };
    let silent = selection.actual.is_empty();
    if silent {
        return Some("only affected groups without targets match the file".to_owned());
    }
    let tests = match &mapped?.runner {
        Runner::Cargo(tests) => {
            let own = tests.unselected(&input.source, &selection.actual);
            own.into_iter().chain(tests.unshared(&selection)).collect()
        }
        Runner::Pytest => Vec::new(),
    };
    let example = tests.first()?;
    Some(format!(
        "the affected groups that match the file leave out tests that a change of that source runs, such as {example}"
    ))
}

fn mapped<'a>(
    context: &'a Context,
    check: &'a Check,
    files: &'a [PathBuf],
) -> Result<Option<Mapped<'a>>> {
    let command = check
        .command
        .as_ref()
        .and_then(|name| context.config.commands.get(name));
    let Some(command) = command else {
        return Ok(None);
    };
    let unmapped = check.affected.is_empty();
    if unmapped {
        return Ok(None);
    }
    let Some(runner) = Runner::infer(&context.root, files, command)? else {
        console::stdout(format!(
            "UNCHECKED [{}]: its command runs neither cargo test nor pytest, so whether its affected groups select every test was not checked",
            check.id
        ));
        return Ok(None);
    };
    Ok(Some(Mapped {
        check,
        runner,
        cwd: &command.cwd,
        files,
        map: AffectedMap::new(check)?,
    }))
}

fn gaps(mapped: &Mapped<'_>) -> Result<Vec<Gap>> {
    let mut gaps = Vec::new();
    for path in included(mapped.check, mapped.files)?.filter(|path| mapped.runner.reads(path)) {
        let location = path.display().to_string();
        let message = match finding(mapped, path) {
            Some(message) => Some(message),
            None => unplaced(mapped, path)?,
        };
        gaps.extend(message.map(|message| Gap { location, message }));
    }
    let groups = mapped.check.affected.iter();
    let targets: BTreeSet<&String> = groups.flat_map(|group| &group.targets).collect();
    for target in targets {
        let dead = !live(mapped, target)?;
        if dead {
            gaps.push(Gap {
                location: CHECKS.to_owned(),
                message: format!(
                    "affected target {target} matches no test module, so it selects nothing; name the place its tests moved to or remove it"
                ),
            });
        }
    }
    Ok(gaps)
}

fn unplaced(mapped: &Mapped<'_>, path: &Path) -> Result<Option<String>> {
    let everything = mapped.runner.everything();
    let Some(targets) = mapped.map.targets(path) else {
        return Ok(None);
    };
    let selected = targets.iter().any(|target| *target == everything);
    let gap = match &mapped.runner {
        Runner::Cargo(tests) if !selected => tests.unplaced(path)?,
        Runner::Cargo(_) | Runner::Pytest => None,
    };
    Ok(gap.map(|gap| {
        format!(
            "no module of the crates that were read holds the tests of this file, and the reading is incomplete at {gap}; repair that place so that the tests can be matched with the affected groups"
        )
    }))
}

fn finding(mapped: &Mapped<'_>, path: &Path) -> Option<String> {
    let targets = mapped.map.targets(path)?;
    let silent = targets.is_empty();
    if silent {
        return Some(format!(
            "only affected groups without targets match this file, so changing it selects no tests; add it to a group whose targets exercise it, or map it to '{}' (every test) when its consumers are unknown",
            mapped.runner.everything()
        ));
    }
    let unselected: Vec<&str> = match &mapped.runner {
        Runner::Pytest => {
            let name = path.file_name().and_then(|name| name.to_str());
            let mut places = targets.iter().map(|target| collected(mapped, target));
            let selected = places.any(|place| path.starts_with(place));
            let test = name.filter(|name| python_test_file(name) && !selected);
            test.into_iter().collect()
        }
        Runner::Cargo(tests) => tests.unselected(path, &targets),
    };
    let complete = unselected.is_empty();
    (!complete).then(|| {
        format!(
            "no affected group that matches this file targets {}, so the gate never selects it for its own change; add it or its directory to the targets of a group that matches the file",
            unselected.join(", ")
        )
    })
}

fn live(mapped: &Mapped<'_>, target: &str) -> Result<bool> {
    match &mapped.runner {
        Runner::Pytest => {
            let place = collected(mapped, target);
            Ok(mapped.files.iter().any(|path| path.starts_with(&place)))
        }
        Runner::Cargo(tests) => tests.named_by(target),
    }
}

fn collected(mapped: &Mapped<'_>, target: &str) -> PathBuf {
    let file = target.split("::").next().unwrap_or_default();
    normalized(&Path::new(mapped.cwd).join(file))
}

fn normalized(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                result.pop();
            }
            Component::Normal(part) => result.push(part),
            Component::Prefix(_) | Component::RootDir | Component::CurDir => {}
        }
    }
    result
}
