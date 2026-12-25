use super::open_queue::Queue;
use super::planning::planned;
use super::refusal::refuse;
use super::report::reported;
use super::request::{Ledger, Request};
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result};
use std::path::PathBuf;

pub struct Outcome {
    report: String,
    ledger: Ledger,
    _turn: Option<fs::File>,
}
impl Outcome {
    pub fn report(&self) -> &str {
        &self.report
    }
    pub fn ledger(&self) -> Ledger {
        self.ledger
    }
}

pub fn run(context: &Context, request: &Request) -> Result<Outcome> {
    let turn = match request.ledger() {
        Ledger::Changed => Some(turn(context)?),
        Ledger::Unchanged => None,
    };
    let queue = Queue::open(context)?;
    refuse(&queue, request)?;
    let change = planned(&queue, request)?;
    let report = reported(&queue, request, &change)?;
    change.apply(&context.root)?;
    Ok(Outcome {
        report,
        ledger: request.ledger(),
        _turn: turn,
    })
}
pub fn turn(context: &Context) -> Result<fs::File> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    fs::create_dir_all(&memory)?;
    let turn = fs::open(&memory)?;
    turn.lock()
        .with_context(|| format!("cannot lock {}", memory.display()))?;
    Ok(turn)
}
pub fn writes(context: &Context, request: &Request) -> Result<Vec<PathBuf>> {
    let queue = Queue::open(context)?;
    Ok(planned(&queue, request)?.paths())
}
