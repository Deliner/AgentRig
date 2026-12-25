---
name: edit-plan
description: Maintain outcomes and acceptance explicitly selected for execution now; keep future ideas in Drafts.
---

# Keep current execution tied to the agreed outcome

A plan selects work to execute now; recording an idea does not select it.
Preserve the agreed result, acceptance and authorization across planning,
delivery, interruption and archival.

## Select and continue

Read the cards in Plan and Backlog and State; reconcile them with Git and the
current instruction. Every new product outcome but small work requires an
agreed Backlog card through edit-backlog. Selection requires agreed behavior and acceptance,
resolved behavior-changing questions and the user's selection of execution and
order. Do not take another Backlog card automatically. Explicit maintenance is
independently authorized.

`just ledger select KEY-N...` moves agreed cards unchanged from Backlog to Plan,
all or none, instead of paraphrasing them into a second specification. Preserve
criterion IDs, wording and the executor's ownership of implementation choices.
Backlog holds only ready cards, read blind on their way in (edit-backlog), so
selection asks no new reading and no new confirmation of the text. One
instruction to execute a selected set authorizes all of its cards without
repeated permission; only the acceptance that mode slave asks before each merge
remains (execute-plan-feature). Interruption or context reset does not cancel unfinished
authorized work.

An After line must justify execution order, not introduce unrelated outcomes.
Use execute-plan-feature for delivery and prerequisites; a new product outcome
cannot bypass agreement by being called a prerequisite. Work necessary for
current acceptance cannot be deferred merely to claim completion.

## Defer or complete without losing meaning

Only the user defers execution. Then record progress, blocker, branch and
resumption condition in the card's results/, run `just ledger defer KEY-N` and
reconcile the After lines it names. A blocker alone keeps the card in Plan
with that record through execute-plan-feature; interruption alone is not
deferral.

Archive a completed card automatically in the final VAC without another
confirmation: record its acceptance verification in results/, bind each criterion
to its invariant and have the scenarios compared with the tests (edit-invariants), write the section
Defect if the card repairs an error found in the base branch (edit-backlog), and
run `just ledger archive KEY-N`; a card of small work goes there straight from
Drafts (edit-backlog). An archived card keeps its number and is not an
execution queue.

## Repository binding

Read paths.memory and key in .agentrig/project.yaml. A card is KEY-N.md, or the
directory KEY-N/ holding KEY-N.md and only assets/, results/ and scenarios.md;
its first line is `# KEY-N — title` and its sections are those edit-backlog
gives: Goal, Criteria and Out of scope, then Constraints, Materials, Open and
Defect.
It lies in exactly one of Drafts/, Backlog/, Plan/ and Archive/ in the memory
directory and moves between them by `just ledger` commands as the same file or
directory with the same number; a card that gains materials becomes the
directory. No index lists the cards; an
archive kept from the earlier Plan and Backlog indexes stays as it is, and an
archived card written in the prior sections Context, Proposal and Expected
benefit keeps them.

Plan runs in ascending order of numbers. An `After: KEY-M, KEY-K` line under
the heading runs a card after the named cards, which exist and form no cycle.
The active card is the one whose number the current branch carries as the
configured prefix followed by KEY-N-name; the session start names it. An empty
Plan is valid.

Never reuse or renumber a card. A move rewrites the links into the card and
reports the ledger check. Use edit-backlog for out-of-scope ideas, save only on
the user's word and resume authorized work. Use execute-plan-feature for verification and integration.
