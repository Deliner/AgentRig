use crate::project_memory::cards::{Card, Shelf, held};
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub(super) struct Queue<'a> {
    pub context: &'a Context,
    pub memory: PathBuf,
    pub cards: BTreeMap<u32, Card>,
}

impl<'a> Queue<'a> {
    pub fn open(context: &'a Context) -> Result<Self> {
        let memory = fs::relative(&context.root, &context.config.paths.memory)?;
        let cards = held(context, &memory)?;
        Ok(Self {
            context,
            memory,
            cards,
        })
    }
    pub fn card(&self, number: u32) -> Result<&Card> {
        let name = self.name(number);
        self.cards
            .get(&number)
            .with_context(|| format!("there is no card {name}"))
    }
    pub fn name(&self, number: u32) -> String {
        format!("{}-{number}", self.context.config.key)
    }
    pub fn shown_memory(&self) -> &Path {
        self.memory.trim_prefix(&self.context.root)
    }
    pub fn directory(&self, shelf: Shelf) -> PathBuf {
        self.shown_memory().join(shelf.directory())
    }
}
