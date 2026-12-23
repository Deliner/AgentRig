use super::glob_patterns::globs;
use anyhow::{Result, ensure};
use std::path::Path;

#[derive(Clone, Copy)]
pub struct IncludeEntries<'a> {
    pub include: &'a [String],
    pub empty: &'a [String],
}

impl<'a> IncludeEntries<'a> {
    pub fn validate_empty(self) -> Result<()> {
        let unknown = self
            .empty
            .iter()
            .find(|entry| !self.include.contains(entry));
        ensure!(
            unknown.is_none(),
            "empty entry '{}' is not an entry of the include beside it",
            unknown.map_or("", String::as_str)
        );
        Ok(())
    }

    pub fn selecting_nothing<P: AsRef<Path>>(self, paths: &[P]) -> Result<Vec<&'a String>> {
        let mut idle = Vec::new();
        for entry in self.include {
            let glob = globs(std::slice::from_ref(entry))?;
            let selects_nothing = !paths.iter().any(|path| glob.is_match(path));
            if selects_nothing {
                idle.push(entry);
            }
        }
        Ok(idle)
    }

    pub fn faults<P: AsRef<Path>>(self, paths: &[P]) -> Result<Vec<String>> {
        let idle = self.selecting_nothing(paths)?;
        let unmarked = idle
            .iter()
            .filter(|entry| !self.empty.contains(entry))
            .map(|entry| {
                format!(
                    "include entry '{entry}' selects nothing in the project; correct it or, while what it names does not exist yet, list it under `empty` beside this include"
                )
            });
        let outdated = self
            .empty
            .iter()
            .filter(|entry| !idle.contains(entry))
            .map(|entry| {
                format!(
                    "include entry '{entry}' is listed under `empty` but selects something now; remove it from `empty`"
                )
            });
        Ok(unmarked.chain(outdated).collect())
    }
}
