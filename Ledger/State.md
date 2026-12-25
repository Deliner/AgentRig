# State

## Focus

RIG-239, VAC 25: repair the two findings of the twenty-third review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: 88f4f7ca55b27041cefa362277ff4161e8b0889e before this VAC

## Progress

- `errors/ignored_error.rs` judges `name @ pattern` by the pattern it captures, also inside `Err(…)`.
- Both skills say that a function called inside `.map_err(…)` does not count as reading the error and name
  `.inspect_err(…)` for a report.
- Guesses kept for the results: `doctor` stops at the first unreadable settings file; an inverted `NotFound` guard is
  clean; an `Option` of a match judged by an outer `let … else` is a finding; `return Err(x).or(Ok(1))` is a failure.

## Verification

- 249 tests of the languages, the input check, the marks and the skills passed; `just lint` clean; the samples of
  reviews 20 to 23 give the expected lines.
- The new build linted 924 files of the Cargo cache with the same number of findings as before.

## Blockers

None.

## Next action

Twenty-fourth review of the whole branch by a new agent; then results, archive, pin, merge. Then RIG-234, RIG-207.
