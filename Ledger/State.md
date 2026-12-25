# State

## Focus

RIG-239, VAC 10: repair the five findings of the eighth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: 39cbac39240cd63b30e0f0dd0a2a0cb16d3977af before this VAC

## Progress

- A read whose error is lost inside a judged expression is reported beside the verdict on another call, so an exception
  for the verdict no longer hides it.
- `.unwrap_or(Err(…))` keeps the error, as `.map_or(Err(…), …)` does.
- `let … else` on the failure side is judged like the same `if let`; `None` is a pattern, not a name.
- A `return` leaves only the closure or `async` block that holds it, for `unsynced-rename`.
- Two results in one tuple stay unseen; both skills name it.

## Verification

- 19 tests of the two repaired rules and the source parsers passed; `just lint` and candidate-lint clean; the samples
  of reviews 3, 4, 7 and 8 give the expected lines, known bounds aside.

## Blockers

None.

## Next action

Ninth review of the whole branch by a new agent; then results, archive, pin and merge. After that RIG-234, RIG-207.
