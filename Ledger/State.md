# State

## Focus

RIG-239, VAC 24: repair the four findings of the twenty-second review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: b72cd013e7eda27e82c5d64d9a4220f74572b595 before this VAC

## Progress

- `errors/way_out.rs` climbs from the failed call outwards. Where the call stands in a condition, a matched value, a
  `let … else` or a guard, the way goes on into what that construct chooses; a `return` around it is an answer.
- `break` with the label of a block ends at the block; `continue` in a `loop` is no way past the loop.
- A name checked by `is_err()` first is lost when some way of that `if` leaves with an ordinary answer; the same walk
  decides it, and both skills say so.
- Bounds for the results: `Err(…)` inside a spawned `async` block and `Err(…).ok()` count as a failure; a retry in a
  loop is a finding.

## Verification

- 248 tests of the languages, the input check, the marks and the skills passed; `just lint` clean; the samples of
  reviews 19 to 22 give the expected lines.
- The new build linted 924 files of the Cargo cache in 4 seconds with the same number of findings as before.

## Blockers

None.

## Next action

Twenty-third review of the whole branch by a new agent; then results, archive, pin, merge. Then RIG-234, RIG-207.
