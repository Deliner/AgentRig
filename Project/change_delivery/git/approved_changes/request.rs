// DECISION: D261
use super::content::committed;
use super::waiting::{Judge, Texts};
use crate::shared::atomic_files::Overlay;
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::{Context, FILE as PROJECT, module};
use crate::shared::vcs::Repository;
use crate::structural_lint::clippy_settings::holds_settings;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn requested_weakening(
    context: &Context,
    repository: &Repository<'_>,
    overlay: &Overlay,
) -> Result<Vec<String>> {
    let mode = crate::project_config::runtime_records::mode(context)?;
    let committed = committed(repository)?;
    let judge = Judge::of(context, mode, &committed)?;
    let mut paths = context.protection.lint().to_vec();
    let modules = [PROJECT.to_owned(), module("checks"), module("rust")];
    paths.extend(modules.map(PathBuf::from));
    let known = committed.keys().map(PathBuf::from);
    paths.extend(known.filter(|path| holds_settings(path)));
    let mut weakening = Vec::new();
    for path in paths {
        let name = path.display().to_string();
        let Some(subject) = judge.subject(&name) else {
            continue;
        };
        let weakened = judge.weakened(
            subject,
            Texts {
                committed: text(repository.committed_file(&path)?),
                current: text(requested(context, overlay, &path)?),
            },
        );
        let weakens = !weakened.is_empty();
        if weakens {
            weakening.push(format!("{name}: {}", weakened.join(", ")));
        }
    }
    Ok(weakening)
}

fn requested(context: &Context, overlay: &Overlay, path: &Path) -> Result<Option<Vec<u8>>> {
    match overlay.proposed(path)? {
        Some(proposed) => Ok(Some(proposed)),
        None => Ok(fs::present(fs::read(context.root.join(path)))?),
    }
}

fn text(content: Option<Vec<u8>>) -> Option<String> {
    let Ok(text) = String::from_utf8(content?) else {
        return None;
    };
    Some(text)
}
