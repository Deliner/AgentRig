// DECISION: D280
use crate::command_runner::jobs::{Bounded, Ended, Invocation, bounded};
use crate::settings_model::project_model::{Context, HookEvent, ProjectHook};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(10);
const AGENT: &str = "AGENTRIG_AGENT";

struct Run {
    printed: Vec<String>,
    refusal: Option<String>,
}

pub(super) fn refusal(configured: &Context, input: &str) -> Option<String> {
    run(configured, HookEvent::PreToolUse, input).refusal
}

pub(super) fn at_start(configured: &Context, input: &str) -> Vec<String> {
    let Run { printed, refusal } = run(configured, HookEvent::SessionStart, input);
    let named = refusal.map(|refusal| format!("AgentRig: {refusal}"));
    printed.into_iter().chain(named).collect()
}

fn run(configured: &Context, event: HookEvent, input: &str) -> Run {
    let deadline = Instant::now() + LIMIT;
    let mut printed = Vec::new();
    let declared = configured.config.hooks.project.iter();
    for hook in declared.filter(|hook| hook.event().name() == event.name()) {
        match passed(configured, hook, input, deadline) {
            Ok(text) => printed.extend(text),
            Err(reason) => {
                let refusal = Some(format!("project hook {} {reason}", hook.name()));
                return Run { printed, refusal };
            }
        }
    }
    Run {
        printed,
        refusal: None,
    }
}

fn passed(
    configured: &Context,
    hook: &ProjectHook,
    input: &str,
    deadline: Instant,
) -> Result<Option<String>, String> {
    let argv = hook.argv();
    let named = Path::new(&argv[0]);
    let local = named.components().count() > 1;
    let program = if local {
        configured.root.join(named)
    } else {
        named.to_owned()
    };
    let agent = configured.caller.agent;
    let invocation = Invocation {
        program: &program,
        arguments: &argv[1..],
        directory: &configured.root,
        variables: agent
            .map(|agent| (AGENT, agent.name()))
            .into_iter()
            .collect(),
    };
    let ran = bounded(invocation, input.as_bytes(), deadline);
    judged(ran.map_err(|error| format!("could not run: {error:#}"))?)
}

fn judged(ran: Bounded) -> Result<Option<String>, String> {
    let Bounded {
        ended,
        stdout,
        stderr,
    } = ran;
    match ended {
        Ended::Exited(status) if status.success() => Ok(text(&stdout)),
        Ended::Exited(status) => {
            let said: Vec<String> = [stderr, stdout]
                .iter()
                .filter_map(|bytes| text(bytes))
                .collect();
            let said = said.join("\n");
            Err(format!("failed with {status}\n{said}"))
        }
        Ended::Overran => Err(format!(
            "hung and was stopped: the project hooks of one event share {} seconds",
            LIMIT.as_secs()
        )),
    }
}

fn text(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes).trim().to_owned();
    let blank = text.is_empty();
    (!blank).then_some(text)
}
