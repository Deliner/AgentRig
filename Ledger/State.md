# State

## Focus

RIG-239, VAC 22: repair the two findings of the twentieth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: 3175619fb2023d4e14dec0afe71ae10e566cf2d3 before this VAC

## Progress

- New `errors/way_out.rs` walks every way from a branch through the rest of its block. A caught failure of a file
  call is kept only when each of them ends in a failure; it replaces the look at single lines after the branch.
- `else`, a condition on `is_ok` or `is_err`, `if let Err(_)` and match arms use the same walk.
- So `else { return Ok(None); }` before a later `Err(…)` is a finding, and `if strict { return Err(…); } Err(…)` is
  none.
- Bounds for the results: a retry in a loop and `ExitCode::from(1)` stay findings, `Path::new("…")` stays unseen.

## Verification

- 243 tests of the languages, the input check, the marks and the skills passed; `just lint` clean; the samples of
  reviews 15, 16, 19 and 20 give the expected lines.
- The new build linted 924 files of the Cargo cache in 4 seconds with the same number of findings as before.

## Blockers

None.

## Next action

Twenty-first review of the whole branch by a new agent; then results, archive, pin, merge. Then RIG-234, RIG-207.
