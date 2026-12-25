use crate::settings_model::diagnostics::named_skills::{
    Force, SkillCall, SkillDirectories, explanation,
};
use crate::settings_model::project_model::{Agent, Caller, PROJECT_SKILLS};
use serde_json::Value;
use std::{fmt, path::Path};

const DEFAULT_SERVICE: &str = ".agentrig";
const DEFAULT_SKILLS: &str = ".agentrig/skills";

pub struct Guidance<'a> {
    pub level: &'a str,
    pub id: &'a str,
    pub location: &'a str,
    pub message: &'a str,
    pub skill: &'a str,
    pub rerun: &'a str,
}
impl fmt::Display for Guidance<'_> {
    // DECISION: D293
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(&self.line())?;
        let unnamed = self.skill == UNNAMED_SKILL;
        if unnamed {
            return Ok(());
        }
        let calls = [SkillCall::of(self.skill)];
        let why = explanation(&calls, Force::Hint, "work accordingly");
        write!(output, "\n\n{why}")
    }
}
impl Guidance<'_> {
    pub fn line(&self) -> String {
        let advisory = self.level.eq_ignore_ascii_case("warning");
        let action = if advisory { "Consider" } else { "Apply" };
        format!(
            "{level} [{id}] {location}: {message}. ACTION: {action} {skill}. RERUN: {rerun}",
            level = self.level.to_uppercase(),
            id = self.id,
            location = self.location,
            message = self.message,
            skill = self.skill,
            rerun = self.rerun
        )
    }
}
pub const UNNAMED_SKILL: &str = "the repair skill named by config_skill in .agentrig/project.yaml, by default .agentrig/skills/repair/SKILL.md";
pub(super) fn configured(root: &Path) -> Option<Value> {
    let path = root.join(".agentrig/project.yaml");
    crate::settings_model::strict_yaml::read::<Value, _>(&path, |path| {
        crate::system_access::fs_with_context::read_to_string(path)
    })
    .ok()
}
fn through(root: &Path, config: Option<&Value>, agent: Option<Agent>) -> Caller {
    let skills = config
        .and_then(|config| config.pointer("/paths/skills"))
        .and_then(Value::as_str);
    match skills {
        Some(skills) => Caller {
            root: root.to_owned(),
            skills: skills.into(),
            agent,
        },
        None => Caller::plain(root),
    }
}
// DECISION: D188
pub fn caller(root: &Path, agent: Option<Agent>) -> Caller {
    through(root, configured(root).as_ref(), agent)
}
// DECISION: D293
// DECISION: D298
pub fn skill_directories(root: &Path) -> SkillDirectories {
    let config = configured(root);
    let setting = |pointer: &str| {
        let value = config.as_ref().and_then(|config| config.pointer(pointer));
        let value = value.and_then(Value::as_str);
        value.filter(|value| !value.is_empty())
    };
    let service = setting("/paths/service").unwrap_or(DEFAULT_SERVICE);
    SkillDirectories {
        rig: root.join(setting("/paths/skills").unwrap_or(DEFAULT_SKILLS)),
        project: root.join(service).join(PROJECT_SKILLS),
    }
}
pub(super) fn repair(root: &Path, config: &Value, agent: Option<Agent>) -> Option<String> {
    let skill = config.get("config_skill").and_then(Value::as_str)?;
    Some(through(root, Some(config), agent).skill(skill))
}
// DECISION: D188
pub fn config_skill(root: &Path, agent: Option<Agent>) -> Option<String> {
    repair(root, &configured(root)?, agent)
}
