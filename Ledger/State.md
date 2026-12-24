# State

## Focus

RIG-235, first VAC: the rule kinds of AC3, AC4 and AC7 with their tests and repair skills.
The user confirmed the structure-only card text without another blind reading and said to start.

## Workspace

Branch: feature/RIG-235-structure-rules
Revision: 674ec4f1f95a0a0702fb748437cfe4558dfdda77
Uncommitted: the rewritten card in `Ledger/Plan/RIG-235` and its new `results/roles.md` and `results/questions-8.md`.

## Progress

- Kinds `entry-code` (AC3), `program-root` (AC4) and `tests-in-product` (AC7) exist with skills and tests.
- They are neither enabled in `.agentrig/lint.yaml` nor delivered by init: the installed runtime does not know them yet.
- Skills no longer advise code in an entry; the group `skills/structure` holds the entry skills.
- In the rig `entry-code` finds 252 items in 34 entries; the other two kinds find nothing.
- Input, output and tests through input left the card; `results/roles.md` keeps them, no card holds them.

## Verification

- `structural_lint::`, `project_setup::` and `agent_hooks::` tests pass; the last lint repairs reran only
  the evaluation tests.
- Candidate lint reports only the directory size of `results/`, which this commit leaves out.

## Blockers

- The card cannot be committed: `results/` has 17 files, the limit is 15, and agent commands cannot move Ledger files.
  The user was asked to move `blind-*.md` into `results/readings/`; the work on code goes on without it.

## Next action

Move the code out of the rig's 34 entries, pin and enable the rules, then dissolve `Project/shared` (AC2, AC12, AC13).
