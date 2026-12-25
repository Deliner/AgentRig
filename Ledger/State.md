# State

## Focus

RIG-239, VAC 9: repair the four findings of the seventh review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: 531b9d25f84249814b706b4e72429436dfb2cc0f before this VAC

## Progress

- `if let Err(error) = … && error.kind() != …` is a finding again when the body loses the error.
- `match` and `if let` on `.err()` are judged like the same forms on the result; `map_or(Err(…), …)` is clean.
- A named result whose failure ends the function with an ordinary answer is a finding, a later use notwithstanding.
- The two forms of a result, `Ok`/`Err` and the option left by `.ok()` or `.err()`, live in `rust/errors/outcome.rs`.
- `File::sync_all(&file)` and `File::sync_data(&file)` count as a sync before a rename.

## Verification

- Tests of the three rules passed (29), `just lint` clean; the samples of reviews 3, 4, 6 and 7 give the expected
  lines, known bounds aside.

## Blockers

None.

## Next action

Eighth review of the whole branch by a new agent; then results, archive, pin and merge. After that RIG-234, RIG-207.
