# State

## Focus

RIG-212: each criterion of a delivered card names a recorded invariant or the agreed `Check: manual`.

## Workspace

Branch: feature/RIG-212-criteria-as-invariants, from master 7007504. After it come RIG-239, RIG-234 and RIG-207.

## Progress

`ledger archive` and the ledger check refuse a card that enters the archive with an unbound criterion.
The skills hold the binding, the manual mark and the verbatim comparison task. Invariants I026 to I028 are recorded.

## Verification

Tests of project_memory, change_delivery and project_setup passed (328); lint and the ledger check passed.
The full suite was not run.

## Blockers

None. The same exception in AGENTS.md and CLAUDE.md waits for the user; it does not stop the merge.

## Next action

Review of the branch by a new agent, then the comparison of scenarios with tests, results, archive, pin, merge.
