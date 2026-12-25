use crate::settings_model::project_model::Caller;
use crate::structural_lint::actionable_findings::{Diagnostic, print_diagnostics};
use crate::structural_lint::clippy::Clippy;
use crate::structural_lint::rule_evaluation::{Location, Mode, analyze};
use crate::structural_lint::rule_identities::Level;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::path::Path;

const CONFIG_SKILL: &str = "repair (set config_skill in the lint configuration)";

#[derive(Clone, Copy)]
pub enum Format {
    Json,
    Text,
}

pub(super) struct Output<'a> {
    pub(super) format: Format,
    pub(super) warnings: bool,
    pub(super) mode: Mode<'a>,
    pub(super) rerun: Option<&'a str>,
    pub(super) caller: &'a Caller,
}
pub fn run(location: Location<'_>, caller: &Caller, format: Format, mode: Mode<'_>) -> Result<i32> {
    run_output(
        location,
        Output {
            format,
            warnings: false,
            mode,
            rerun: None,
            caller,
        },
    )
}
pub fn check(
    location: Location<'_>,
    caller: &Caller,
    rerun: &str,
    clippy: Option<Clippy<'_>>,
) -> Result<i32> {
    let output = |mode| Output {
        format: Format::Text,
        warnings: false,
        mode,
        rerun: Some(rerun),
        caller,
    };
    let settings = run_output(location, output(Mode::ConfigCheck))?;
    let refused = settings != 0;
    if refused {
        return Ok(settings);
    }
    run_output(location, output(Mode::Lint { clippy }))
}
// DECISION: D188
pub(super) fn run_output(location: Location<'_>, output: Output<'_>) -> Result<i32> {
    let Location { root, config: path } = location;
    let command = match output.mode {
        Mode::ConfigCheck => "lint-config-check",
        Mode::Lint { .. } => "lint",
    };
    let result = analyze(location, output.mode);
    let (mut diagnostics, config_error) = match result {
        Ok(mut items) => {
            for item in &mut items {
                item.skill = output.caller.skill(&item.skill);
            }
            (items, false)
        }
        Err(error) => (vec![configuration_error(path, output.caller, error)], true),
    };
    diagnostics.retain(|item| output.warnings || item.level.blocking());
    let args = rerun_args(command, path, &output);
    for item in &mut diagnostics {
        item.rerun = output.rerun.map(str::to_owned).unwrap_or_else(|| {
            crate::settings_model::diagnostics::rerun_command::rerun(root, &args)
        });
    }
    let failed = diagnostics.iter().any(|item| item.level.blocking());
    match output.format {
        Format::Json => console::stdout(serde_json::to_string(&diagnostics)?),
        Format::Text => {
            let configuration_valid = output.mode.config_check() && !config_error;
            if configuration_valid {
                console::stdout(format!("Lint configuration is valid: {}", path.display()));
            }
            print_diagnostics(&diagnostics);
        }
    }
    Ok(if config_error { 2 } else { i32::from(failed) })
}
fn rerun_args(command: &str, path: &Path, output: &Output<'_>) -> Vec<String> {
    let mut args = vec![
        command.into(),
        "--config".into(),
        path.to_string_lossy().into_owned(),
    ];
    let json = match output.format {
        Format::Json => Some("--json"),
        Format::Text => None,
    };
    let warnings = output.warnings.then_some("--warnings");
    args.extend([json, warnings].into_iter().flatten().map(String::from));
    args
}
pub(super) fn configuration_error(
    path: &Path,
    caller: &Caller,
    error: anyhow::Error,
) -> Diagnostic {
    let mut message = format!("{error:#}");
    let declared = configuration_skill(path).unwrap_or_else(|unread| {
        message.push_str(&format!("; config_skill is unknown: {unread}"));
        None
    });
    let skill = declared.map_or_else(|| CONFIG_SKILL.to_owned(), |skill| caller.skill(&skill));
    Diagnostic {
        rule: "configuration".into(),
        path: path.display().to_string(),
        level: Level::Error,
        actual: None,
        limit: None,
        skill,
        message,
        line: None,
        symbol: None,
        rerun: String::new(),
    }
}
fn configuration_skill(path: &Path) -> fs::Result<Option<String>> {
    let source = fs::present(fs::read_to_string(path))?;
    Ok(source.and_then(|source| declared_skill(path, &source)))
}
fn declared_skill(path: &Path, source: &str) -> Option<String> {
    let value: serde_json::Value = crate::settings_model::strict_yaml::decode(source).ok()?;
    let skill = value.get("config_skill")?.as_str()?;
    match value.get("skill_root").and_then(serde_json::Value::as_str) {
        Some(root) => {
            let candidate = path.parent()?.join(root).join(skill);
            Some(
                candidate
                    .canonicalize()
                    .unwrap_or(candidate)
                    .to_string_lossy()
                    .into_owned(),
            )
        }
        None => Some(skill.into()),
    }
}
