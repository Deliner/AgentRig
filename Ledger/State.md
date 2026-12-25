# State

## Focus

RIG-239, VAC 17: repair the three findings of the fifteenth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: 46681c9bdfb0f1191a88d7d84fe732aea6c9a953 before this VAC

## Progress

- A link that leads to itself is no file for `fs::file`, so the `tools` check no longer stops at it.
- `.ok().map_or_else(|| Err(…), …)` keeps the error like `map_or` and `unwrap_or_else`.
- A fallback whose every branch of an `if` or `match` changes a file or leaves is an action; the analysis moved from
  `result_fate.rs` into the new `rust/errors/other_action.rs`.
- Bound for the results: a fallback through `hard_link`, which is not in the list of file changes, is a finding.

## Verification

- 62 tests of the rules, the input check, the tools check, the file access, the source parsers and the skills passed;
  `just lint` clean; the samples of reviews 14 and 15 give the expected lines.
- The new build linted 924 files of the Cargo cache in 4 seconds with the same number of findings as before.

## Blockers

None.

## Next action

Sixteenth review of the whole branch by a new agent; then results, archive, pin and merge. After that RIG-234, RIG-207.
