---
name: execute-plan-feature
description: Deliver or resume an authorized product feature through verified atomic changes and adapt its delivery plan when blockers or new requirements arise. Use for product work governed by the configured Plan; explicit worker-administration requests remain independently authorized.
---

# Execute feature delivery

Run `just resume` to observe Git operations, State revision and the latest check evidence; reconcile those facts before choosing the next step. An unfinished check is not proof that a process is still running. Read .agentrig/project.yaml for paths and the queue key and .agentrig/git.yaml for Git base/prefix, then the configured State, the active card that the session start names, the cards in Plan, applicable decisions and invariants, and Git state. Reconcile State's recorded task, current VAC, verification, blockers, and next action against the actual branch, diff, and recent commits; a crash can leave it stale. Follow explicit superseding decisions. Treat the agreed card as the result contract: its Goal, its Criteria with their scenarios, its Out of scope, its Constraints and the materials it lists as requirement; the executing agent chooses architecture and implementation within its Constraints. Preserve the accepted source version and criterion IDs. A feature may be a substantial MVP capability or an observable improvement such as optimization.

Plan holds only cards explicitly selected for execution now in the current session or resumed task. The active card is the one whose number the current branch carries, and one card is delivered at a time. Without one, use an existing current delivery instruction to take the first ready card of Plan in ascending number, whose After line names only archived cards, or resume a paused one from its results/; otherwise stop. A card goes from Drafts, where a thought waits unfinished, through Backlog, an unordered collection of agreed cards, to Plan; neither of the first two is an execution queue. Use edit-backlog to keep drafts, to deliver a card of small work straight from Drafts and to agree a card, read blind, before it enters Backlog. All other new product outcomes require that source before Plan. One instruction to execute a selected set authorizes autonomous completion of its ready cards in Plan order; do not request confirmation between cards. Context reset or interruption alone does not cancel current authorized work.

Keep product implementation in the configured source locations. Change worker policy or tooling only when explicitly requested or when delivery cannot satisfy the existing contract without it. Record decisions only for genuine durable contextual choices, and invariants only for must-hold behavior with an executable configured test oracle.

## Start and implement

From a clean configured base branch, use `just feature-start KEY-N-name` with the card's number, so the branch carries it; it refuses a name without a card of Drafts, Backlog or Plan, and a delivered card needs a new one. Keep every temporary, trial or measuring file of the card in `.tmp/KEY-N/`, which that command creates and Git ignores. For existing work, resume its retained branch instead of creating a replacement. Record useful branch/resume context in the card's results/; Git contains the completed VACs.

Before each verified atomic change (VAC), state in the current context: "After this change, X becomes possible; verify it through Y." Choose an observable result and a falsifiable check. A VAC is one cohesive, independently checkable and revertible change, potentially spanning several files, tool calls, and corrections. It need not deliver a whole feature. Choose the next step from current evidence without prescribing all future implementation steps.

Edit, run focused checks, and correct freely within the VAC. Resolve implementation questions from the accepted contract and existing rules, choosing the simplest sufficient solution without returning routine technical choices to the user. New validation, restrictions, normalization, formats, options and side effects require a concrete contractual or necessary technical basis; do not add behavior as a precaution. Apply the scope and acceptance rules in edit-backlog. Add or update tests when needed to verify changed behavior; a no-op or a prose edit does not require invented tests. Failed checks permit immediate correction. Inspect and stage only the coherent change, then describe the intended result, observed verification and any remaining limits in the commit message. On a branch that carries a card its first line is `KEY-N: what it changes` with that card, at most 100 characters in all, and a commit that removes the record of a decision or invariant names its number; the reference hook refuses another message after the gate, so write it right at once. A passing check is evidence only for the behavior it exercises. The pre-commit hook runs the configured staged-tree gate; explicit affected-path groups may select test targets. Do not routinely repeat that gate manually before committing; use `just check --only CHECK_ID` for a focused retry, adding `--staged` when checking the index. Selective test evidence does not prove the full suite passed. Integration runs the gate with tests selected by the configured map for the whole branch; never replace either required gate with an agent-selected subset.

Finish or deliberately discard only the current uncommitted VAC before beginning the next. Preserve unrelated work. Completed VACs are commits; there is no separate VAC registry, per-edit lock, or requirement to provoke a failed commit before fixing code.

Use edit-state to refresh the compact State snapshot at meaningful VAC boundaries, blockers, handoffs, and before known interruptions/context resets. Include updates in the relevant VAC. Record only observed verification results and distinguish integration still to be performed from integration already observed in Git. On branch handoff or resume, reconcile State for the destination rather than carrying stale completion claims. Use edit-plan, edit-decisions, and edit-invariants before changing their respective memory files or details.

## Adapt the plan

Classify an obstacle against current acceptance:

- A technical difficulty within the current contract stays inside the feature. Change the implementation or next VAC.
- A necessary independent prerequisite may precede a paused card only when its agreed card and required scope are already authorized. Name it in the paused card's After line. Necessary technical work within the accepted outcome stays inside that feature; do not invent a product card to bypass agreement.
- An improvement outside current acceptance is offered in chat under edit-backlog and saved only on the user's word, without delivery priority. It does not interrupt autonomous execution.
- New instructions may select additional outcomes for the current session. Record that scope and actual prerequisites, keeping one active card. Requests to remember future work use edit-backlog's chat agreement before saving. Do not interrupt the current VAC unless the instruction changes current scope or makes that VAC obsolete.

A card enters Plan only from Backlog, agreed and authorized for current execution or as a prerequisite within that accepted scope. Keep stable numbers and record the reason/source in results/. An observed opportunity does not authorize a new outcome. Do not turn every implementation step into a feature or split solely because work is large.

When work reveals an improvement or hypothesis outside current acceptance, use edit-backlog to present it without saving an unapproved card, then resume the task. Recording an approved idea does not expand delivery scope. Work needed for current acceptance must still be completed or reported as a blocker.

If the accepted behavior is genuinely contradictory or requires unavailable external input, record the blocker and retained branch, continue independent authorized cards, and include unresolved items in the batch report instead of asking routine questions or guessing requirements. Do not proceed with dependent work. If no authorized work can proceed, report the concrete blocker without claiming completion.

If later work is required for current acceptance, the current feature remains incomplete. Perform that work inside it or explicitly revise the result contract under the user's authorization. Do not silently shrink acceptance to manufacture completion.

## Pause and hand off

The steps below pause the card in Plan on a blocker within selected current work. Only the user defers execution to a later task; then use edit-backlog to record progress, blocker, retained branch and resumption condition in the card's results/, which keeps its contract and needs no new agreement, then run `just ledger defer KEY-N` and reconcile the After lines it names. Preserve unfinished work; interruption alone is not deferral.

1. Inspect the current diff. Finish and verify the current VAC if it remains useful, or discard only its own uncommitted changes. Do not reset the branch's verified commits, delete its branch, or discard unrelated work.
2. In a separate plan-only VAC, record the concrete blocker, retained branch and condition for resumption in the card's results/, and name the necessary prerequisite in its After line. Take up the prerequisite if its After line names only archived cards and delivery is authorized; otherwise no card is active. Commit only these card changes and note that commit's hash.
3. With a clean working tree, return to the configured base branch using `just write -- git switch <base>`, create the prerequisite branch with `just feature-start KEY-N-name` for the prerequisite card, and carry over the plan-only commit with `just write -- git cherry-pick --no-commit <plan-commit>`, committing it under the number of the prerequisite card. Inspect the carried diff; it must contain no unfinished product code. Resolve any card conflict against current configured base branch without dropping newer cards or moves.
4. Deliver the prerequisite there. If the blocker instead requires external input and no prerequisite can proceed, stop with the retained branch and resume condition recorded; do not create speculative features.

The prerequisite branch carries the updated Plan to the configured base branch through its normal integration. Never merge the paused feature merely to publish a plan change. Existing unrelated work that prevents a clean switch must be preserved separately or left in its current checkout.

## Resume

After the prerequisite is accepted and integrated, switch to the paused feature's retained branch from a clean working tree. Reconcile it with current configured base branch using `just write -- git rebase --rebase-merges <base>`. Resolve conflicts using the latest delivered cards as the baseline: preserve newly archived prerequisites and later instructions rather than restoring stale records.

Reassess retained VACs against the new prerequisite and current acceptance. The cards its After line names must be archived before it resumes. Update its results/ and verify affected behavior before committing the resumption VAC. Reuse valid work and revise obsolete work; do not assume old verification proves the rebased result.

## Complete and integrate

Verify each agreed acceptance criterion and record its ID, met/violated/not-verified result and actual evidence in the card's results/. Inspect the diff for unsupported restrictions, transformations and side effects as well as missing behavior. Unverified criteria cannot be reported as passed. If the card repairs an error found in the base branch, write its section Defect as edit-backlog describes; an error of this branch alone gets none. Record actual checks and results in the relevant VAC and State. Apply edit-plan and run `just ledger archive KEY-N` in the final VAC, which keeps the card's number, acceptance, evidence and live links. Current work may reference archived prerequisites. Unmet acceptance remains required work. An empty Plan is valid; after integration continue the next ready card from the already authorized set without another permission request.

Before integration, assess the whole branch semantically; VACs need only their mechanical checks. Confirm that behavior sits with its owner and that public boundaries and added complexity are justified. Compare every relaxed lint, architecture or check setting with the original requirement; the changed YAML does not justify itself. Correct instructions, skills and READMEs that contradict the delivered behavior. Passing lint is not architectural approval.

Then have a new agent review the committed branch by review-branch: repair what the branch broke, save an older error as a draft and keep the answer in the card's results/. `just feature-merge` refuses a branch without an answer on its current content, unless it changes only cards, ordinary documents or the pin.

Move what is worth keeping from `.tmp/KEY-N/` into the card's results/: a successful merge deletes that directory without asking. Commit the completion state and run `just feature-merge`. It rebases divergent work onto current configured base branch, verifies the integrated candidate, and merges without flattening feature commits. Keep the feature branch. After conflicts or rebase, reconcile the cards and re-verify the affected result.

Plan changes, VACs and product completion have different boundaries: saving an idea does not authorize execution, a passing VAC does not prove full acceptance, and delivery reaches the configured base branch only after integration succeeds. The final VAC can archive completed cards; failed integration remains current work recorded in State, not a reason to claim completion.
