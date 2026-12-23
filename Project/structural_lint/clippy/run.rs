use super::invocation::Invocation;
use super::messages::{Locations, Message};
use super::workspace::{self, Workspace};
use crate::structural_lint::clippy_settings::Search;
use anyhow::{Context, Result, ensure};
use std::path::Path;
use std::process::Output;

// DECISION: D239
#[derive(Clone, Copy)]
pub struct Clippy<'a> {
    pub manifest: &'a Path,
    pub skills: &'a Path,
    pub launch: &'a dyn Fn(&[String]) -> Result<Output>,
}

impl Clippy<'_> {
    pub fn messages(self, root: &Path) -> Vec<Message> {
        self.checked(root).unwrap_or_else(|error| {
            vec![Message {
                rule: "clippy".to_owned(),
                path: self.manifest.trim_prefix(root).display().to_string(),
                line: None,
                text: format!("Clippy could not check the project: {error:#}"),
                skill: None,
            }]
        })
    }
    fn checked(self, root: &Path) -> Result<Vec<Message>> {
        let manifest = self
            .manifest
            .to_str()
            .context("the Cargo manifest path is not UTF-8")?;
        let workspace = self.workspace(manifest)?;
        let directory = self
            .manifest
            .parent()
            .context("the Cargo manifest lies in no directory")?;
        let settings = Search { root, directory }.verified(&workspace.packages)?;
        let settings = settings
            .to_str()
            .context("the path of the Clippy settings is not UTF-8")?;
        let invocation = Invocation {
            manifest,
            settings,
            library: workspace.library,
        };
        let locations = Locations {
            root,
            workspace: &workspace.root,
            manifest: self.manifest,
            skills: self.skills,
        };
        let mut found: Vec<Message> = Vec::new();
        for features in workspace.features {
            let output = (self.launch)(&invocation.argv(*features))?;
            let messages = locations.messages(&output.stdout)?;
            let failed = !output.status.success() && messages.is_empty();
            ensure!(!failed, "cargo clippy failed: {}", stderr(&output));
            let fresh: Vec<Message> = messages
                .into_iter()
                .filter(|message| !found.contains(message))
                .collect();
            found.extend(fresh);
        }
        Ok(found)
    }
    fn workspace(self, manifest: &str) -> Result<Workspace> {
        let inspect = ["cargo", "metadata", "--no-deps", "--format-version", "1"];
        let inspect = inspect.into_iter().chain(["--manifest-path", manifest]);
        let metadata = (self.launch)(&inspect.map(String::from).collect::<Vec<_>>())?;
        ensure!(
            metadata.status.success(),
            "cargo metadata failed: {}",
            stderr(&metadata)
        );
        workspace::read(&metadata.stdout)
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}
