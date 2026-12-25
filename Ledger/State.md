# State

## Focus

RIG-239, VAC 23: repair the three findings of the twenty-first review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: e8d9685693949605ed7c59c3e91e3b2f1b13ebaa before this VAC

## Progress

- Only `errors/way_out.rs` now decides whether a branch fails: when every way from it ends in a failure. The weaker
  test, one `Err(…)` anywhere in the branch, is gone, so `if strict { return Err(…); } Ok(None)` is a finding.
- A failure inside a call or `Some(…)` counts, a labelled turn ends at its loop, `async` is a boundary, and the walk
  goes on into the blocks around the call. `exit(0)` is no failure.
- Both skills name what a failure is and what stays unrecognized: a failure bound to a name, code after a loop.
- Bounds for the results: an `Err(…)` passed to another function counts as handed on; a rename at the start of a loop
  body with the write at its end is not seen; a retry in a loop is a finding.

## Verification

- 245 tests of the languages, the input check, the marks and the skills passed; `just lint` clean; the samples of
  reviews 19, 20 and 21 give the expected lines.
- The new build linted 924 files of the Cargo cache in 4 seconds with the same number of findings as before.

## Blockers

None.

## Next action

Twenty-second review of the whole branch by a new agent; then results, archive, pin, merge. Then RIG-234, RIG-207.
