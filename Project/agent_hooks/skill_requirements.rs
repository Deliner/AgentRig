// DECISION: D047
use super::client_protocol::text;
use super::client_protocol::{context, deny};
use super::marked_code::{self, Mark};
use crate::project_config::shell_areas::shell_areas;
use crate::settings_model::diagnostics::named_skills::{Force, SkillCall, explanation};
use crate::settings_model::paths::globs;
use crate::settings_model::project_model::Context;
use crate::settings_model::project_model::HookEvent;
use crate::settings_model::project_model::Hooks;
use crate::settings_model::project_model::Route;
use crate::settings_model::project_model::RouteEvent;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub struct Occurrence {
    route: usize,
    area: String,
    reason: String,
    enforcement: Enforcement,
}
pub fn edits(configured: &Context, paths: &[PathBuf]) -> Result<Vec<Occurrence>> {
    let mut found = Vec::new();
    for (route, settings) in configured.config.hooks.skill_routes().enumerate() {
        let include = globs(&settings.include)?;
        let listens = settings.events.contains(&RouteEvent::Edit);
        for path in paths
            .iter()
            .filter(|path| listens && include.is_match(path))
        {
            let enforcement = Enforcement::of(settings);
            found.push(occurrence(route, path, "edit", enforcement));
        }
    }
    Ok(found)
}
// DECISION: D196
pub fn writes(configured: &Context, paths: &[PathBuf]) -> Vec<Occurrence> {
    let mut found = Vec::new();
    for (route, settings) in configured.config.hooks.skill_routes().enumerate() {
        let covered = |path: &&PathBuf| shell_areas(settings).any(|area| area.overlaps(path));
        for path in paths.iter().filter(covered) {
            let enforcement = Enforcement::of(settings);
            found.push(occurrence(route, path, "shell write", enforcement));
        }
    }
    found
}
// DECISION: D196
pub fn queued(configured: &Context, paths: &[PathBuf]) -> Vec<Occurrence> {
    let mut found = writes(configured, paths);
    for occurrence in &mut found {
        occurrence.enforcement = Enforcement::Required;
    }
    found
}
fn occurrence(route: usize, path: &Path, action: &str, enforcement: Enforcement) -> Occurrence {
    let area = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Occurrence {
        route,
        area: area.display().to_string(),
        reason: format!("{action} of {}", path.display()),
        enforcement,
    }
}
pub fn events(configured: &Context, event: RouteEvent, reason: &str) -> Vec<Occurrence> {
    let routes = configured.config.hooks.skill_routes().enumerate();
    routes
        .filter(|(_, settings)| settings.events.contains(&event))
        .map(|(route, settings)| Occurrence {
            route,
            area: reason.into(),
            reason: reason.into(),
            enforcement: Enforcement::of(settings),
        })
        .collect()
}
// DECISION: D298
const PROJECT_RANK: &str = "This skill belongs to the project: it adds to the rig's requirements or tightens them; where it contradicts a skill of the rig, follow the skill of the rig.\n  ";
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
    pub fn agent(self) -> &'a str {
        self.agent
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
    let routes: Vec<&Route> = configured.config.hooks.skill_routes().collect();
    for occurrence in found {
        let route = routes[occurrence.route];
        let known = read.contains(&json!(fs::relative(&configured.root, &route.skill)?));
        if known {
            continue;
        }
        let key = json!([route.skill, occurrence.area]);
        let repeated = !occurrence.enforcement.stops() && hinted.contains(&key);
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

// DECISION: D281
pub fn unread(state: &Value, reader: Reader<'_>, mut marked: BTreeSet<Mark>) -> BTreeSet<Mark> {
    let read = entries(state, READ, reader);
    marked.retain(|mark| !read.contains(&json!(mark.id)));
    marked
}

pub struct Answer {
    pub discipline: Option<String>,
    pub found: Vec<Occurrence>,
    pub unread: BTreeSet<Mark>,
    pub notes: Vec<String>,
}
struct Demanded<'a> {
    calls: Vec<SkillCall>,
    stopped: Vec<&'a str>,
}
fn demanded<'a>(configured: &Context, found: &'a mut [Occurrence]) -> Demanded<'a> {
    let routes: Vec<&Route> = configured.config.hooks.skill_routes().collect();
    found.sort_by(|left, right| (left.route, &left.reason).cmp(&(right.route, &right.reason)));
    let found: &'a [Occurrence] = found;
    let same_skill = |left: &Occurrence, right: &Occurrence| {
        routes[left.route].skill == routes[right.route].skill
    };
    let mut calls = Vec::new();
    let mut stopped = Vec::new();
    for group in found.chunk_by(same_skill) {
        // DECISION: D213
        let required = group.iter().any(|item| item.enforcement.stops());
        let enforcement = if required {
            stopped.extend(group.iter().map(|item| item.reason.as_str()));
            Enforcement::Required
        } else {
            Enforcement::Guidance
        };
        calls.push(requirement(configured, group, enforcement));
    }
    stopped.sort_unstable();
    stopped.dedup();
    Demanded { calls, stopped }
}
impl Answer {
    pub fn blocks(&self) -> bool {
        let routed = self.found.iter().any(|item| item.enforcement.stops());
        let marked = !self.unread.is_empty();
        self.discipline.is_some() || routed || marked
    }
    pub fn output(mut self, configured: &Context, tool: &str) -> Option<Value> {
        let Demanded { calls, stopped } = demanded(configured, &mut self.found);
        let routed = !stopped.is_empty();
        let marked = marked_code::reasons(&self.unread);
        let unread = marked_code::demand(&self.unread);
        let blocking = routed || unread.is_some() || self.discipline.is_some();
        let force = if routed { Force::Stop } else { Force::Hint };
        let explained = explained(&calls, force);
        let verdict = match (blocking, explained.is_some()) {
            (true, _) => Verdict::Stops,
            (false, true) => Verdict::Suggests,
            (false, false) => Verdict::Allows,
        };
        let reasons: Vec<&str> = stopped
            .into_iter()
            .chain(marked.iter().map(String::as_str))
            .collect();
        let status = verdict.status(tool, &reasons);
        let mut parts: Vec<String> = self.discipline.into_iter().collect();
        parts.extend(unread);
        parts.extend(explained);
        parts.extend(self.notes);
        let silent = parts.is_empty();
        if silent {
            return None;
        }
        let message = format!("{status}\n\n{body}", body = parts.join("\n\n"));
        Some(if blocking {
            deny(&message)
        } else {
            context(HookEvent::PreToolUse, &message)
        })
    }
}
#[derive(Clone, Copy)]
enum Enforcement {
    Required,
    Guidance,
}
impl Enforcement {
    fn of(route: &Route) -> Self {
        if route.block {
            Self::Required
        } else {
            Self::Guidance
        }
    }
    fn stops(self) -> bool {
        match self {
            Self::Required => true,
            Self::Guidance => false,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Required => "Required",
            Self::Guidance => "Guidance",
        }
    }
}
// DECISION: D293
fn explained(calls: &[SkillCall], force: Force) -> Option<String> {
    let then = match force {
        Force::Stop => "work accordingly and retry the call",
        Force::Hint | Force::Protected => "work accordingly",
    };
    let named = !calls.is_empty();
    named.then(|| explanation(calls, force, then))
}
#[derive(Clone, Copy)]
enum Verdict {
    Stops,
    Suggests,
    Allows,
}
impl Verdict {
    fn status(self, tool: &str, stopped: &[&str]) -> String {
        let what = match stopped {
            [] => ". Apply what follows, then retry the same call".to_owned(),
            reasons => format!(": {}", reasons.join("; ")),
        };
        match self {
            Self::Stops => format!("AgentRig stopped this {tool} call before it ran{what}."),
            Self::Suggests => format!("AgentRig suggests a skill for this {tool} call."),
            Self::Allows => format!("AgentRig allowed this {tool} call."),
        }
    }
}
fn requirement(configured: &Context, group: &[Occurrence], enforcement: Enforcement) -> SkillCall {
    let hooks = &configured.config.hooks;
    let routes: Vec<&Route> = hooks.skill_routes().collect();
    // DECISION: D188
    let skill = configured.caller.skill(&routes[group[0].route].skill);
    let mut reasons: Vec<&str> = group.iter().map(|item| item.reason.as_str()).collect();
    reasons.dedup();
    let mut sources: Vec<String> = group.iter().map(|item| source(hooks, item.route)).collect();
    sources.dedup();
    let kind = enforcement.label();
    let note = format!(
        "{kind} for {reasons}. Source: {sources}.\n  {rank}",
        reasons = reasons.join("; "),
        sources = sources.join(", "),
        rank = rank(hooks, group[0].route)
    );
    SkillCall { path: skill, note }
}
// DECISION: D298
fn source(hooks: &Hooks, route: usize) -> String {
    match own(hooks, route) {
        Some(skill) => format!("paths in {}", skill.skill),
        None => format!("hooks.routes[{route}]"),
    }
}
fn rank(hooks: &Hooks, route: usize) -> &'static str {
    match own(hooks, route) {
        Some(_) => PROJECT_RANK,
        None => "",
    }
}
fn own(hooks: &Hooks, route: usize) -> Option<&Route> {
    let index = route.checked_sub(hooks.routes.len())?;
    hooks.project_skills.get(index)
}
