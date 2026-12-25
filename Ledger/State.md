# State

## Focus

RIG-239, VAC 21: repair the three findings of the nineteenth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: 7896ea8fb100bc91bc19a9da64c515d501aabc29 before this VAC

## Progress

- After `if let Ok(…) = CALL { return … }` the rest of the block is judged as a whole: when it reaches a certain
  failure and no line before it can leave otherwise, the error is not lost, with a message or a log in between too.
- The gate README and the skills handle-discarded, handle-error and sync-before-rename name the calls that stay
  unseen: by a name taken from a module in another file, and with explicit type arguments.

## Verification

- 241 tests of the languages, the input check, the marks and the skills passed; `just lint` clean; the samples of
  reviews 15, 16 and 19 give the expected lines.
- The new build linted 924 files of the Cargo cache in 5 seconds with the same number of findings as before.

## Blockers

None.

## Next action

Twentieth review of the whole branch by a new agent; then results, archive, pin and merge. Then RIG-234, RIG-207.
