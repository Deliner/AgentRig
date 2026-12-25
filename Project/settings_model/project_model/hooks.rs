use anyhow::{Error, Result, ensure};
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use std::{ffi::OsStr, path::Path};

#[derive(Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Hooks {
    #[serde(default)]
    pub routes: Vec<Route>,
    pub reminder: Option<String>,
    pub discipline_skill: Option<String>,
    // DECISION: D213
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub protected: Vec<String>,
    // DECISION: D280
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project: Vec<ProjectHook>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub include: Vec<String>,
    pub skill: String,
    #[serde(default = "changes")]
    pub events: Vec<RouteEvent>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub block: bool,
}
impl Route {
    // DECISION: D298
    pub fn ensure_unclaimed<'a>(&self, mut rig: impl Iterator<Item = &'a str>) -> Result<()> {
        let skill = &self.skill;
        let taken = rig.any(|name| name.eq_ignore_ascii_case(skill_name(skill)));
        ensure!(
            !taken,
            "{skill}: a skill of the rig has this name; ask the user to rename the directory of the project skill"
        );
        Ok(())
    }
}
pub fn skill_name(path: &str) -> &str {
    let directory = Path::new(path).parent().and_then(Path::file_name);
    directory.and_then(OsStr::to_str).unwrap_or(path)
}
// DECISION: D047
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RouteEvent {
    Edit,
    Shell,
    Check,
}
fn changes() -> Vec<RouteEvent> {
    vec![RouteEvent::Edit, RouteEvent::Shell]
}
// DECISION: D280
#[derive(Clone, Copy, Serialize)]
pub enum HookEvent {
    PreToolUse,
    SessionStart,
}
impl HookEvent {
    const ALL: [Self; 2] = [Self::PreToolUse, Self::SessionStart];
    pub fn name(self) -> &'static str {
        match self {
            Self::PreToolUse => "PreToolUse",
            Self::SessionStart => "SessionStart",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declared {
    #[serde(default)]
    name: String,
    #[serde(default)]
    event: String,
    #[serde(default)]
    argv: Vec<String>,
}

#[derive(Serialize)]
pub struct ProjectHook {
    name: String,
    event: HookEvent,
    argv: Vec<String>,
}
impl ProjectHook {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn event(&self) -> HookEvent {
        self.event
    }
    pub fn argv(&self) -> &[String] {
        &self.argv
    }
}
impl TryFrom<Declared> for ProjectHook {
    type Error = Error;
    fn try_from(declared: Declared) -> Result<Self> {
        let Declared { name, event, argv } = declared;
        let unnamed = name.trim().is_empty();
        ensure!(!unnamed, "a project hook needs a name");
        let known = HookEvent::ALL
            .into_iter()
            .find(|known| known.name() == event);
        let events = HookEvent::ALL.map(HookEvent::name).join(" or ");
        let Some(known) = known else {
            anyhow::bail!("project hook {name}: event must be {events}, not {event:?}");
        };
        let programless = argv.first().is_none_or(|program| program.is_empty());
        ensure!(
            !programless,
            "project hook {name}: argv must start with its program"
        );
        Ok(Self {
            name,
            event: known,
            argv,
        })
    }
}
impl<'de> Deserialize<'de> for ProjectHook {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let declared = Declared::deserialize(deserializer)?;
        Self::try_from(declared).map_err(D::Error::custom)
    }
}
