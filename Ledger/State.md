# State

## Focus

RIG-239, VAC 26: repair the three findings of the twenty-fourth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: e7c15ce8db0d8c6aed4fdc4e541e11ebf178aa31 before this VAC

## Progress

- `.map_err(…)` of a file change keeps the error when its closure logs it, also when the closure then returns it.
- A pattern behind `&`, such as `&Err(_)`, is judged by the pattern inside, as one behind `name @` is.
- The skill handle-discarded puts an exception above the line the finding names, which is the line of the call.
- Guesses kept for the results: `.ok().flatten()` over a read may be reported twice on one line; `Option::None` after
  a log is not taken for the answer `None`; the `tools` check no longer reads an untracked file through a symlink.

## Verification

- 250 tests of the languages, the input check, the marks and the skills passed; `just lint` clean; the samples of
  reviews 20 to 24 give the expected lines.
- The new build linted 924 files of the Cargo cache with the same number of findings as before.

## Blockers

None.

## Next action

Twenty-fifth review of the whole branch by a new agent; then results, archive, pin, merge. Then RIG-234, RIG-207.
