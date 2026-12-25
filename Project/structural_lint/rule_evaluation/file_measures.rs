use crate::structural_lint::languages::{self, Analysis, Context};
use crate::structural_lint::rule_identities::{CONTRACT_FILENAME, Kind, Structure};
use crate::structural_lint::rule_set::lint_config;
use crate::structural_lint::targeting::{inventory::Inventory, lint_targets};
use crate::system_access::fs_with_context as fs;
use crate::system_access::parallel_map::in_parallel;
use anyhow::Result;
use std::collections::HashMap;
use std::path::Path;

pub(super) fn syntax_analyses<'a>(
    root: &Path,
    paths: &[&'a Path],
    context: Context<'_>,
) -> Result<HashMap<&'a Path, Result<Analysis>>> {
    let analyses = in_parallel(paths, |path| {
        let source = fs::read_to_string(root.join(path))?;
        languages::analyze(path, &source, context)
    })?;
    Ok(paths.iter().copied().zip(analyses).collect())
}

type Measures = Vec<(Option<usize>, usize)>;

const DUMP_NAMES: &[&str] = &["utils", "helpers", "misc", "common", "shared"];
pub(super) fn structural_measurements(
    root: &Path,
    rule: &lint_config::Rule,
    selected: &lint_targets::Selected<'_>,
    inventory: &Inventory,
) -> Result<Measures> {
    let file = root.join(selected.path);
    let unmeasured = || anyhow::anyhow!("rule kind {} has no structural metric", rule.kind);
    let Kind::Structure(structure) = rule.kind else {
        return Err(unmeasured());
    };
    Ok(match structure {
        Structure::NonblankLines => measured_text(&file, nonblank_lines)?,
        Structure::LineWidth => measured_text(&file, line_widths)?,
        Structure::ForbiddenFile => vec![(None, 1)],
        Structure::DirectoryEntries => {
            vec![(
                None,
                inventory.file_entries(selected.path, CONTRACT_FILENAME),
            )]
        }
        Structure::DumpName => dump_name(selected.path),
        Structure::SameText => same_text(root, rule, selected, inventory)?,
        Structure::FunctionLines
        | Structure::ProgramLanguage
        | Structure::EmbeddedText
        | Structure::DirectoryArchitecture
        | Structure::TestPlacement
        | Structure::TestInCodeFile
        | Structure::FileCycle
        | Structure::EntryUse
        | Structure::EntryBypass
        | Structure::EntryCode
        | Structure::ProgramRoot
        | Structure::TestsInProduct
        | Structure::UnopenedPub => return Err(unmeasured()),
    })
}
fn measured_text(file: &Path, measure: fn(&str) -> Measures) -> Result<Measures> {
    let source = String::from_utf8(fs::read(file)?);
    Ok(source.map(|source| measure(&source)).unwrap_or_default())
}
fn nonblank_lines(source: &str) -> Measures {
    let count = source
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    vec![(None, count)]
}
fn line_widths(source: &str) -> Measures {
    source
        .lines()
        .enumerate()
        .map(|(index, line)| (Some(index + 1), line.chars().count()))
        .collect()
}
// DECISION: D195
fn same_text(
    root: &Path,
    rule: &lint_config::Rule,
    selected: &lint_targets::Selected<'_>,
    inventory: &Inventory,
) -> Result<Measures> {
    let listed = lint_targets::select(rule, inventory)?;
    let first = listed.first().map_or(selected.path, |first| first.path);
    let differs = fs::read(root.join(first))? != fs::read(root.join(selected.path))?;
    Ok(if differs { vec![(None, 1)] } else { Vec::new() })
}
fn dump_name(path: &Path) -> Measures {
    let name = path.file_name().and_then(|name| name.to_str());
    let dump = name.is_some_and(|name| DUMP_NAMES.contains(&name));
    if dump { vec![(None, 1)] } else { Vec::new() }
}
