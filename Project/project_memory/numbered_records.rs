use super::registry;
use super::registry::Catalog;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::collections::BTreeSet;

pub fn shown(context: &Context, catalog: Catalog, id: &str) -> Result<String> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    registry::lookup(&memory, catalog, id)
}

pub fn live_numbers(context: &Context) -> Result<BTreeSet<String>> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    Ok(registry::Numbers::read(&memory)?.live())
}
