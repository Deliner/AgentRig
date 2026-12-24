# State

## Focus

RIG-246: each card has `.tmp/KEY-N/` for temporary files. Selected set after it, in this order: RIG-213, 237, 238,
211, 212, 239, 234, 207.

## Workspace

Branch: feature/RIG-246-card-scratch
Revision: 07efb74 (base)

## Progress

`feature-start` opens the directory, `feature-merge` removes it, the sweep keeps those of other cards and
`ledger delete` removes the one of the deleted card. Owner: `Project/project_memory/cards/scratch.rs`.
The blind readings of the selected cards lie in `.tmp/RIG-207/readings/`, each to be copied into its card's results/.

## Verification

Start, sweep, state and queue tests passed (31) before a type annotation and formatting; the gate reruns them.

## Blockers

None.

## Next action

Commit, pin the revision with `just propose-pin HEAD`, commit the pin, `just feature-merge`, then start RIG-213.
