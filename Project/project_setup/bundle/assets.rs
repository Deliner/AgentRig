use crate::project_memory::{Catalog, GLOSSARY, NEXT, NORTH_STAR, state_template};
use std::collections::BTreeMap;

// DECISION: D282
pub(super) fn memory() -> anyhow::Result<BTreeMap<&'static str, String>> {
    let mut files = BTreeMap::new();
    for catalog in Catalog::ALL {
        let name = catalog.directory();
        let columns = catalog.columns().join(" | ");
        let separator = columns
            .split('|')
            .map(|_| "---")
            .collect::<Vec<_>>()
            .join(" | ");
        let first = catalog.id(1);
        files.insert(
            name,
            format!("# {name}\n\n{NEXT}{first}\n\n| {columns} |\n| {separator} |\n"),
        );
    }
    files.insert("State", state_template());
    files.insert(NORTH_STAR, "# North Star\n".into());
    files.insert(GLOSSARY, "# Glossary\n".into());
    Ok(files)
}

// DECISION: D191
// DECISION: D195
pub(super) fn instructions(config: &crate::settings_model::project_model::Config) -> String {
    let body = format!(
        "# Project development\n\nAGENTS.md (Codex) and CLAUDE.md (Claude Code) are one text: edit both together; the same-text lint rule fails a commit when they differ.\n\nThis repository contains the consumer project. The portable worker is installed under {service}; its configuration modules are .agentrig/*.yaml. Develop the project sources selected by paths.sources.\n\nRead {memory}/State.md and what the session start names, the card whose number the current branch carries or else {memory}/Plan/, then reconcile them with version control before resuming work. Apply the installed complexity-discipline and execute-plan-feature skills under {skills}. The project's own skills lie in {project_skills}/, and new ones are created there. Apply type-driven-discipline when a value carries an invariant, a mode or a lifecycle, and testing-discipline whenever you add or change tests. Before editing memory, read the matching edit-plan, edit-backlog, edit-decisions, edit-invariants or edit-state skill.\n\nA task has one card, named by the queue key and a number, that lies in exactly one of {memory}/Drafts/, {memory}/Backlog/, {memory}/Plan/ and {memory}/Archive/ and moves between them unchanged by `just ledger` commands. A card is saved, changed, moved or deleted only on the user's word; only an older error that a branch review proved is saved as a draft at once, and a card that repairs an error of the base branch gets its section Defect at delivery, as each criterion gets the line naming its invariant. A thought waits in Drafts; edit-backlog agrees it with the user and has it read blind before it enters Backlog. All new product outcomes pass through Backlog before Plan. Plan holds only agreed cards selected for current or resumed execution. A selected set runs autonomously without repeated questions about implementation or permission between cards; in mode slave each card is merged only after the user accepts it. What an agreed card leaves open, the agent decides itself in mode master by the project's standards and reports in chat; in mode slave it asks the user. Backlog has no execution priority. Follow the canonical skills for unresolved behavior, criterion-based acceptance and moving each delivered card into Archive/. Required work remains in the current task.\n\nUse `just read -- PROGRAM ARGS` for inspection and `just write -- PROGRAM ARGS` for authorized changes. Both run any program in a sandbox: read writes nothing, and write changes the project but neither the files closed to the agent nor .git, which only git started directly by just write changes. Ordinary file editing does not require just write. Deliver cohesive verified changes on the configured feature branch. Commits and `just feature-merge` run the configured gates, and the merge needs the answer of a new agent that reviewed the branch by the review-branch skill. Follow reported repair skills without weakening project policy.\n\n## State\n\n{memory}/State.md holds only the current VAC: task, progress, checks, what is unverified and the next action. Earlier VACs live in Git history, a card's delivery record in its results/. Keep it within 100 nonblank lines of at most 120 characters, which lint checks. Every commit on a feature branch carries the State of its VAC. After a commit the post-commit hook empties State, a feature commit with the empty template is refused, and `just feature-merge` commits the emptied State before merging; describe the next VAC from scratch, keeping only what it needs to continue.\n\n## Commands\n\nThe session start gives the commands and their purposes, and `just list` shows all. A run that repeats gets a command in .agentrig/commands.yaml before its second use; `just sync` gives it `just NAME`, and `announce: context` puts it into every context window. `just check --staged` runs every check a staged change affects in one run; do not run them one by one. Run only the checks the change and its card require, never extra confirmation runs: when fewer checks prove the same, run fewer, and after a small fix rerun only the checks covering the changed code.\n",
        service = config.paths.service,
        memory = config.paths.memory,
        skills = config.paths.skills,
        project_skills = config.paths.project_skills()
    );
    format!("{}\n", wrap(&body, 100))
}
fn wrap(text: &str, width: usize) -> String {
    text.lines()
        .map(|line| fold(line, width))
        .collect::<Vec<_>>()
        .join("\n")
}
fn fold(line: &str, width: usize) -> String {
    let mut rows: Vec<String> = Vec::new();
    for word in line.split_whitespace() {
        match rows.last_mut() {
            Some(row) if row.len() + 1 + word.len() <= width => {
                row.push(' ');
                row.push_str(word);
            }
            _ => rows.push(word.to_owned()),
        }
    }
    rows.join("\n")
}
