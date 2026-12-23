# State

## Focus

RIG-240: a merge keeps other people's work and lets only checked and approved changes into the base. This VAC puts the
agreed card and the whole audit into Plan and saves the draft RIG-239.

## Workspace

Branch: feature/RIG-240-safe-merge, started from 39b134f, the head of feature/RIG-235-project-structure, on the user's
word. RIG-235 is not merged; its finished part enters the base with this card. Project/target/ is not from this work.

## Progress

The card is agreed: blind reading 1 is in results/, the user accepted the proposed readings and skipped a second one.
No finding is repaired yet.

## Verification

The ledger and lint checks passed on the card before the move to Plan.

## Blockers

None. Until AC1 is repaired and installed, feature-merge deletes ignored content such as .cache/audit.

## Next action

Repair the 95 findings with parallel agents divided by files, then build, test and verify every finding alone.
