use super::access::Access;
use super::arguments::{self, Arguments};
use super::capabilities::Capabilities;
use super::checks::Check;
use super::flag::Flag;
use super::git_settings::Git;
use super::hooks::Hooks;
use super::key::Key;
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use serde_json::Value;
use std::collections::BTreeMap;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
// DECISION: D038
pub const FILE: &str = ".agentrig/project.yaml";

pub fn module(section: &str) -> String {
    format!(".agentrig/{section}.yaml")
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    pub runtime: String,
    // DECISION: D282
    pub key: Key,
    pub config_skill: String,
    pub paths: Paths,
    #[serde(default)]
    pub capabilities: Capabilities,
    #[serde(default)]
    pub git: Git,
    #[serde(default)]
    pub commands: BTreeMap<String, Command>,
    #[serde(default)]
    pub checks: Vec<Check>,
    #[serde(default)]
    pub hooks: Hooks,
    #[serde(default)]
    pub oracles: BTreeMap<String, Oracle>,
    #[serde(default)]
    pub tools: Tools,
    #[serde(default)]
    pub rust: Rust,
}
// DECISION: D182
// DECISION: D239
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rust {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<String>,
    #[serde(deserialize_with = "readable_flags")]
    pub rustflags: Vec<String>,
}
// DECISION: D182
fn readable_flags<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    let flags = Vec::<String>::deserialize(deserializer)?;
    let hidden = flags
        .iter()
        .find(|flag| flag.starts_with('@') || flag.contains('\u{1f}'));
    match hidden {
        Some(flag) => Err(D::Error::custom(format!(
            "rustflags item {flag:?} hides other flags from the lint; list each flag as its own item"
        ))),
        None => Ok(flags),
    }
}
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tools {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recognize: Vec<String>,
    #[serde(default)]
    pub locations: Vec<String>,
    #[serde(default)]
    pub entries: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub removed: BTreeMap<String, Removed>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Removed {
    pub purpose: String,
    pub reason: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Paths {
    #[serde(default = "service")]
    pub service: String,
    pub sources: Vec<String>,
    pub memory: String,
    pub skills: String,
    pub lint: String,
    pub runtime: String,
}
// DECISION: D298
pub const PROJECT_SKILLS: &str = "project-skills";
impl Paths {
    pub fn project_skills(&self) -> String {
        self.service_path(PROJECT_SKILLS)
    }
    pub fn service_path(&self, path: &str) -> String {
        format!("{}/{path}", self.service)
    }
    #[must_use]
    pub fn recorded_in(&self, settings: &Value) -> Self {
        let recorded = |name: &str| settings["paths"][name].as_str().map(str::to_owned);
        let sources = settings["paths"]["sources"].as_array().map(|sources| {
            let named = sources.iter().filter_map(Value::as_str);
            named.map(str::to_owned).collect()
        });
        Self {
            service: recorded("service").unwrap_or_else(service),
            memory: recorded("memory").unwrap_or_else(|| self.memory.clone()),
            runtime: recorded("runtime").unwrap_or_else(|| self.runtime.clone()),
            sources: sources.unwrap_or_else(|| self.sources.clone()),
            skills: self.skills.clone(),
            lint: recorded("lint").unwrap_or_else(|| self.lint.clone()),
        }
    }
}
pub(super) fn service() -> String {
    ".agentrig".into()
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub purpose: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    pub argv: Vec<String>,
    #[serde(default = "dot")]
    pub cwd: String,
    #[serde(
        default,
        deserialize_with = "arguments::deserialize",
        serialize_with = "arguments::serialize"
    )]
    pub accepts_args: Arguments,
    #[serde(default)]
    pub access: Access,
    #[serde(default)]
    pub lifetime: Lifetime,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub programs: BTreeMap<String, Program>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Views>,
    // DECISION: D254
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub writes: Vec<String>,
    // DECISION: D254
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_sandboxes: bool,
    #[serde(default, skip_serializing_if = "Announcement::on_request")]
    pub announce: Announcement,
}
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Announcement {
    #[default]
    Listing,
    Context,
}
impl Announcement {
    pub fn in_context(self) -> bool {
        match self {
            Self::Context => true,
            Self::Listing => false,
        }
    }
    fn on_request(&self) -> bool {
        !self.in_context()
    }
}
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Views {
    #[serde(default)]
    pub success: View,
    #[serde(default)]
    pub failure: View,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matching: Vec<String>,
    #[serde(default)]
    pub tail: usize,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subcommands: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deny: Vec<Flag>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
}
#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Lifetime {
    #[default]
    Task,
    Shared,
}
#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Runner {
    Pytest,
    Cargo,
}
#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Oracle {
    pub check: String,
    pub runner: Runner,
    pub target: String,
}
fn dot() -> String {
    ".".into()
}
