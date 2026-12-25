# State

## Focus

RIG-239, VAC 1: config-check names files whose paths Rust code holds and whose change alone runs no tests; the lint
finds a lost error of a file change, a read error passed off as an absent file and a rename without a sync.

## Workspace

Branch: feature/RIG-239-inputs-errors-sync
Revision: 3afefc00b727321bb4c2c662b1d751bdb7b44d9f

## Progress

- Code and tests of AC1, AC2, AC3 are written; skill sync-before-rename is added, handle-error and handle-discarded
  are extended; ten places where the rig itself lost a read error pass it on.
- The kind unsynced-rename is not yet in .agentrig/lint.yaml nor in the init catalog: the installed program does not
  know it before the pin.

## Verification

- just lint, config-check, candidate-lint passed; 287 tests of the touched directories passed.
- Trial on a copy of tiny-wings 5a913434: 341 inputs outside include (the program before: none), and the lost errors
  and the rename the audit of RIG-240 named; no finding in parsing through .ok()?.
- The full suite was not run on this content.

## Blockers

None.

## Next action

Commit, review by a new agent, pin, then enable unsynced-rename in lint.yaml and the init catalog together.
