# State

## Focus

RIG-216 (Ledger/Plan/RIG-216.md), mode master. This VAC delivers AC8: every demand to read a skill carries one
explanation (D248).

## Workspace

Branch: feature/RIG-216-skill-read
Revision: 1466579
Untracked cards in Ledger/Backlog/ are not selected and stay unstaged.

## Progress

Done before this VAC: `just skill` and the blocking route lifted only by that reading (AC4 without this repository's
memory routes, AC5, AC9; D247).
This VAC: Project/shared/diagnostics/skill_demand.rs owns the explanation; hook, commit guard, configuration error,
lint and failure guidance and session start use it; `just skill` runs under an invalid configuration. The full-refresh
stop text keeps its old form until the VAC of AC6.

## Verification

On this content: `just test` 669 passed, `just lint` clean, `just candidate memory-check --root .` clean apart from
three marker inspection warnings. The commit gate has not run yet.

## Blockers

None.

## Next action

Commit this VAC. Then AC2, AC3 and AC7 (`writes` in commands.yaml, hook naming, sandbox deny of skilled paths, no
six-skill list), then AC6 with the full-refresh text of AC8, completion with `just propose-pin HEAD`, and a proposal
making this repository's memory routes blocking.
