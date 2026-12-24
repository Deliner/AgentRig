use super::findings::finding;
use crate::structural_lint::actionable_findings::Diagnostic;
use crate::structural_lint::architecture::{PackageDirectory, Programs, cargo_programs};
use crate::structural_lint::languages::declared_modules;
use crate::structural_lint::rule_set::lint_config::Rule;
use crate::structural_lint::targeting::{inventory::Inventory, lint_targets};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use std::path::Path;

pub(super) fn program_roots(
    root: &Path,
    rule: &Rule,
    inventory: &Inventory,
) -> Result<Vec<Diagnostic>> {
    let mut found = Vec::new();
    for selected in lint_targets::select(rule, inventory)? {
        let other_file = !selected.path.ends_with("Cargo.toml");
        if other_file {
            continue;
        }
        let directory = selected.path.parent().unwrap_or(Path::new(""));
        let Programs { library, roots } = cargo_programs(PackageDirectory { root, directory })?;
        let report = |message: String| -> Result<Diagnostic> {
            let reported = finding(rule, &selected, 1)?;
            let mut item = reported.context("program-root reports at its level")?;
            item.message = message;
            Ok(item)
        };
        let unopened = !roots.is_empty() && !library;
        if unopened {
            found.push(report("the crate builds a program and has no lib.rs; declare its modules in lib.rs and let the program use them through the crate".into())?);
        }
        for path in roots {
            let source = fs::read_to_string(root.join(&path))?;
            for module in declared_modules(&path, &source)? {
                let mut item = report(format!(
                    "the program root declares the module {name}; declare it in lib.rs and use it through the crate",
                    name = module.name
                ))?;
                item.path = path.to_string_lossy().into_owned();
                item.line = Some(module.line);
                item.symbol = Some(module.name);
                found.push(item);
            }
        }
    }
    Ok(found)
}
