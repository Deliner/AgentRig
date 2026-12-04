// DECISION: D047
use super::input::text;
use super::responses::{Event, context, deny};
use crate::project_config::{Context, RouteEvent};
use crate::shared::diagnostics::skill_name;
use crate::shared::paths::{globs, literal};
use anyhow::Result;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub struct Occurrence {
    route: usize,
    area: String,
    reason: String,
}
pub fn edits(configured: &Context, paths: &[PathBuf]) -> Result<Vec<Occurrence>> {
    let mut found = Vec::new();
    for (route, settings) in configured.config.hooks.routes.iter().enumerate() {
        let include = globs(&settings.include)?;
        let listens = settings.events.contains(&RouteEvent::Edit);
        for path in paths
            .iter()
            .filter(|path| listens && include.is_match(path))
        {
            found.push(occurrence(route, path, "edit"));
        }
    }
    Ok(found)
}
// DECISION: D196
pub fn writes(configured: &Context, paths: &[PathBuf]) -> Vec<Occurrence> {
    let mut found = Vec::new();
    for (route, settings) in configured.config.hooks.routes.iter().enumerate() {
        let listens = settings.events.contains(&RouteEvent::Shell);
        for path in paths
            .iter()
            .filter(|path| listens && overlaps(&settings.include, path))
        {
            found.push(occurrence(route, path, "shell write"));
        }
    }
    found
}
fn overlaps(include: &[String], path: &Path) -> bool {
    include.iter().any(|pattern| {
        let literal = literal(pattern);
        path.starts_with(&literal) || literal.starts_with(path)
    })
}
fn occurrence(route: usize, path: &Path, action: &str) -> Occurrence {
    let area = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Occurrence {
        route,
        area: area.display().to_string(),
        reason: format!("{action} of {}", path.display()),
    }
}
pub fn events(configured: &Context, event: RouteEvent, reason: &str) -> Vec<Occurrence> {
    let routes = configured.config.hooks.routes.iter().enumerate();
    routes
        .filter(|(_, settings)| settings.events.contains(&event))
        .map(|(route, _)| Occurrence {
            route,
            area: reason.into(),
            reason: reason.into(),
        })
        .collect()
}
// DECISION: D247
const READ: &str = "read";
const HINTED: &str = "delivered";
pub const WINDOW: [&str; 2] = [READ, HINTED];

#[derive(Clone, Copy)]
pub struct Reader<'a> {
    agent: &'a str,
}
impl<'a> Reader<'a> {
    pub fn of(event: &'a Value) -> Self {
        Self {
            agent: text(event, "agent_id"),
        }
    }
}
pub fn record(state: &mut Value, reader: Reader<'_>, skill: &Path) {
    let mut read = entries(state, READ, reader);
    let skill = json!(skill);
    let unrecorded = !read.contains(&skill);
    if unrecorded {
        read.push(skill);
    }
    state[READ][reader.agent] = Value::Array(read);
}
fn entries(state: &Value, record: &str, reader: Reader<'_>) -> Vec<Value> {
    let entries = state[record][reader.agent].as_array();
    entries.cloned().unwrap_or_default()
}
pub fn pending(
    state: &mut Value,
    reader: Reader<'_>,
    configured: &Context,
    found: Vec<Occurrence>,
) -> Result<Vec<Occurrence>> {
    let read = entries(state, READ, reader);
    let hinted = entries(state, HINTED, reader);
    let mut keys = hinted.clone();
    let mut fresh = Vec::new();
    for occurrence in found {
        let route = &configured.config.hooks.routes[occurrence.route];
        let known = read.contains(&json!(configured.path(&route.skill)?));
        if known {
            continue;
        }
        let key = json!([route.skill, occurrence.area]);
        let repeated = !route.block && hinted.contains(&key);
        if repeated {
            continue;
        }
        let unrecorded = !keys.contains(&key);
        if unrecorded {
            keys.push(key);
        }
        fresh.push(occurrence);
    }
    state[HINTED][reader.agent] = Value::Array(keys);
    Ok(fresh)
}

pub struct Answer {
    pub discipline: Option<String>,
    pub found: Vec<Occurrence>,
    pub notes: Vec<String>,
}
impl Answer {
    pub fn output(mut self, configured: &Context, tool: &str) -> Option<Value> {
        let routes = &configured.config.hooks.routes;
        self.found
            .sort_by(|left, right| (left.route, &left.reason).cmp(&(right.route, &right.reason)));
        let mut blocking = self.discipline.is_some();
        let mut lines: Vec<String> = self.discipline.into_iter().collect();
        let same_skill = |left: &Occurrence, right: &Occurrence| {
            routes[left.route].skill == routes[right.route].skill
        };
        for group in self.found.chunk_by(same_skill) {
            // DECISION: D213
            let required = group.iter().any(|item| routes[item.route].block);
            blocking |= required;
            let enforcement = if required {
                Enforcement::Required
            } else {
                Enforcement::Guidance
            };
            lines.push(requirement(configured, group, enforcement));
        }
        lines.extend(self.notes);
        let silent = lines.is_empty();
        if silent {
            return None;
        }
        let status = if blocking {
            format!(
                "AgentRig stopped this {tool} call before it ran. Apply the requirements below in order, then retry the same call; a required skill stops it until its `just skill` command has run in this context window."
            )
        } else {
            format!("AgentRig allowed this {tool} call. Apply the guidance below to the change.")
        };
        let message = format!("{status}\n\n{}", lines.join("\n\n"));
        Some(if blocking {
            deny(&message)
        } else {
            context(Event::PreToolUse, &message)
        })
    }
}
// DECISION: D062
#[derive(Clone, Copy)]
enum Enforcement {
    Required,
    Guidance,
}
impl Enforcement {
    fn label(self) -> &'static str {
        match self {
            Self::Required => "Required",
            Self::Guidance => "Guidance",
        }
    }
}
fn requirement(configured: &Context, group: &[Occurrence], enforcement: Enforcement) -> String {
    let routes = &configured.config.hooks.routes;
    // DECISION: D188
    let configured_skill = &routes[group[0].route].skill;
    let skill = configured.caller.skill(configured_skill);
    let name = skill_name(configured_skill);
    let mut reasons: Vec<&str> = group.iter().map(|item| item.reason.as_str()).collect();
    reasons.dedup();
    let mut sources: Vec<String> = group
        .iter()
        .map(|item| format!("hooks.routes[{}]", item.route))
        .collect();
    sources.dedup();
    let kind = enforcement.label();
    format!(
        "- {kind}: run `just skill {name}` and apply {skill} for {reasons}. Source: {sources}.",
        reasons = reasons.join("; "),
        sources = sources.join(", ")
    )
}
