use super::skill_refs::skill_name;
use crate::settings_model::strict_yaml;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use serde_json::Value;

// DECISION: D293
const WHY: &str = "Why: you work under the rules of the rig. They exist so that agents can run a project on their own for a long time without losing the quality of its code and architecture; for that, in certain situations the rig requires working by a skill.";

#[derive(Clone, Copy)]
pub enum Force {
    Stop,
    Hint,
    Protected,
}
impl Force {
    fn statement(self) -> &'static str {
        match self {
            Self::Stop => {
                "This is absolute: the call does not run until you have read each required skill; repeating the call or reading a skill file another way does not help."
            }
            Self::Hint => {
                "The action goes ahead, but the rig requires doing this work by the skill: read it now."
            }
            Self::Protected => {
                "This is absolute: the change does not run even after the reading; it is proposed through propose-protected-change."
            }
        }
    }
}

pub struct SkillCall {
    pub path: String,
    pub note: String,
}
impl SkillCall {
    pub fn of(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            note: String::new(),
        }
    }
    pub fn command(&self) -> String {
        format!("`just skill {name}`", name = skill_name(&self.path))
    }
    fn described(&self) -> String {
        let purpose = match description(&self.path) {
            Ok(description) => description,
            Err(error) => format!("its description is unreadable: {error:#}"),
        };
        format!(
            "Skill {name}: {purpose}\n  {note}File: {path}.",
            name = skill_name(&self.path),
            note = self.note,
            path = self.path
        )
    }
}

pub fn explanation(calls: &[SkillCall], force: Force, then: &str) -> String {
    let skills: Vec<String> = calls.iter().map(SkillCall::described).collect();
    let commands: Vec<String> = calls.iter().map(SkillCall::command).collect();
    format!(
        "{WHY}\n\n{skills}\n\n{statement}\n\nDo: run {commands}, {then}.",
        skills = skills.join("\n\n"),
        statement = force.statement(),
        commands = commands.join(" and ")
    )
}

// DECISION: D293
pub fn proposal(protection_skill: &str) -> String {
    let calls = [SkillCall::of(protection_skill)];
    explanation(
        &calls,
        Force::Protected,
        "propose the change for the user's approval",
    )
}

fn description(path: &str) -> Result<String> {
    let source = fs::read_to_string(path)?;
    let opened = source.strip_prefix("---\n");
    let (frontmatter, _) = opened
        .and_then(|rest| rest.split_once("\n---"))
        .context("no frontmatter")?;
    let fields: Value = strict_yaml::decode(frontmatter)?;
    let description = fields["description"].as_str().context("no description")?;
    Ok(description.trim().to_owned())
}
