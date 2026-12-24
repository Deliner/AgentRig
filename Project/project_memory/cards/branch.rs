// DECISION: D282
use super::shelf::CARD_DIRECTORIES;
use crate::project_memory::documents::number;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::Repository;
use anyhow::Result;
use std::path::PathBuf;

pub fn active_card(context: &Context) -> Result<Option<PathBuf>> {
    let Some(repository) = Repository::discover(&context.root)? else {
        return Ok(None);
    };
    card_of(context, &repository.observe()?.branch)
}
pub fn card_of(context: &Context, branch: &str) -> Result<Option<PathBuf>> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    let Some(card) = carried(context, branch) else {
        return Ok(None);
    };
    let places = CARD_DIRECTORIES.map(|directory| memory.join(directory));
    let forms = places
        .iter()
        .flat_map(|place| [place.join(format!("{card}.md")), place.join(&card)]);
    for path in forms {
        let held = fs::try_exists(&path)?;
        if held {
            return Ok(Some(path));
        }
    }
    Ok(None)
}
pub fn carried(context: &Context, branch: &str) -> Option<String> {
    let key = &context.config.key;
    let name = branch.strip_prefix(context.config.git.prefix.as_str())?;
    let numbered = name.strip_prefix(&format!("{key}-"))?;
    let digits = numbered
        .split_once('-')
        .map_or(numbered, |(digits, _)| digits);
    number(digits).map(|number| format!("{key}-{number}"))
}
