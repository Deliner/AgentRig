use super::findings::finding;
use crate::structural_lint::actionable_findings::Diagnostic;
use crate::structural_lint::languages::{SHEBANG_BYTES, program_language};
use crate::structural_lint::rule_set::lint_config::Rule;
use crate::structural_lint::targeting::{inventory::Inventory, lint_targets};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use std::path::Path;

// DECISION: D198
pub(super) fn foreign_programs(
    root: &Path,
    rule: &Rule,
    inventory: &Inventory,
) -> Result<Vec<Diagnostic>> {
    let allowed = rule.allowed_languages.as_deref().unwrap_or_default();
    let list = allowed.join(", ");
    let mut found = Vec::new();
    for selected in lint_targets::select(rule, inventory)? {
        let path = root.join(selected.path);
        let first_line = || Ok(fs::first_line(&path, SHEBANG_BYTES)?);
        let Some(name) = program_language(&path, first_line)? else {
            continue;
        };
        let foreign = !allowed.iter().any(|allowed_name| allowed_name == name);
        if foreign {
            let reported = finding(rule, &selected, 1)?;
            let mut item = reported.context("program-language reports at its level")?;
            item.message = format!(
                "{name} program; allowed languages: {list}; rewrite it in an allowed language"
            );
            found.push(item);
        }
    }
    Ok(found)
}
