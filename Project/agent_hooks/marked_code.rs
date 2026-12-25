// DECISION: D281
use super::client_protocol::{Edited, rewritten};
use super::client_protocol::{paths, target};
use crate::project_memory;
use crate::settings_model::project_model::Context;
use crate::structural_lint::source_parsers::{Region, marked_regions};
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Mark {
    pub id: String,
    pub path: PathBuf,
}
impl Mark {
    fn of(region: &Region<'_>, path: &Path) -> Self {
        Self {
            id: region.id.to_owned(),
            path: path.to_owned(),
        }
    }
}

pub(super) fn edited(configured: &Context, event: &Value) -> Result<BTreeSet<Mark>> {
    let mut found = BTreeSet::new();
    for named in paths(event) {
        let Some(path) = target(&configured.root, event, &named) else {
            continue;
        };
        let Some(before) = source(configured, &path)? else {
            continue;
        };
        let file = Edited {
            named: &named,
            before: &before,
        };
        let after = rewritten(&event["tool_input"], file).unwrap_or_default();
        let mut kept = marked_regions(&path, &after)?;
        for region in marked_regions(&path, &before)? {
            let same = kept
                .iter()
                .position(|other| other.id == region.id && other.text == region.text);
            match same {
                Some(index) => {
                    kept.swap_remove(index);
                }
                None => {
                    found.insert(Mark::of(&region, &path));
                }
            }
        }
    }
    live(configured, found)
}

pub(super) fn written(configured: &Context, named: &[PathBuf]) -> Result<BTreeSet<Mark>> {
    let mut found = BTreeSet::new();
    for path in named {
        let Some(content) = source(configured, path)? else {
            continue;
        };
        let regions = marked_regions(path, &content)?;
        found.extend(regions.iter().map(|region| Mark::of(region, path)));
    }
    live(configured, found)
}

fn source(configured: &Context, path: &Path) -> Result<Option<String>> {
    let memory = path.starts_with(&configured.config.paths.memory);
    if memory {
        return Ok(None);
    }
    let Some(bytes) = fs::file(fs::read(configured.root.join(path)))? else {
        return Ok(None);
    };
    let Ok(content) = String::from_utf8(bytes) else {
        return Ok(None);
    };
    let labelled = ["DECISION: ", "INVARIANT: "]
        .iter()
        .any(|label| content.contains(label));
    Ok(labelled.then_some(content))
}

fn live(configured: &Context, mut found: BTreeSet<Mark>) -> Result<BTreeSet<Mark>> {
    let unmarked = found.is_empty();
    if unmarked {
        return Ok(found);
    }
    let recorded = project_memory::live_numbers(configured)?;
    found.retain(|mark| recorded.contains(&mark.id));
    Ok(found)
}

pub(super) fn reasons(unread: &BTreeSet<Mark>) -> Vec<String> {
    unread
        .iter()
        .map(|mark| {
            let path = mark.path.display();
            format!("change of code marked {id} in {path}", id = mark.id)
        })
        .collect()
}

pub(super) fn demand(unread: &BTreeSet<Mark>) -> Option<String> {
    let commands: BTreeSet<String> = unread
        .iter()
        .map(|mark| {
            let invariant = mark.id.starts_with('I');
            let command = if invariant { "invariant" } else { "decision" };
            format!("`just {command} {id}`", id = mark.id)
        })
        .collect();
    let needed = !commands.is_empty();
    needed.then(|| {
        let listed: Vec<String> = commands.into_iter().collect();
        format!(
            "Marked code states why it is written this way. Do: run {}, then retry the call.",
            listed.join(" and ")
        )
    })
}
