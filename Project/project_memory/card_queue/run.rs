use super::open_queue::Queue;
use super::planning::planned;
use super::refusal::refuse;
use super::report::reported;
use super::request::{Ledger, Request};
use crate::shared::project_model::Context;
use anyhow::Result;
use std::path::PathBuf;

pub struct Outcome {
    pub report: String,
    pub ledger: Ledger,
}

pub fn run(context: &Context, request: &Request) -> Result<Outcome> {
    let queue = Queue::open(context)?;
    refuse(&queue, request)?;
    let change = planned(&queue, request)?;
    let report = reported(&queue, request, &change)?;
    change.apply(&context.root)?;
    Ok(Outcome {
        report,
        ledger: request.ledger(),
    })
}
pub fn writes(context: &Context, request: &Request) -> Result<Vec<PathBuf>> {
    let queue = Queue::open(context)?;
    Ok(planned(&queue, request)?.paths())
}
