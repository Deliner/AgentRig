# State

## Focus

RIG-239, VAC 18: repair the four findings of the sixteenth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: 5a04da0ae59b6e8a27c324eef268fdff8f97af61 before this VAC

## Progress

- An import counts only in the scopes that enclose the call; a module passes it down through `use super::*` or
  `use super::NAME`. The input check and the three rules share this search.
- `Err::<T, E>(…)` is an error like `Err(…)`; one helper `constructs` names both forms for the rules of file errors.
- The `tools` check reads only regular files, never through a link; `fs::file` takes a name too long for the system
  for no file.
- `cloned`, `copied` and `zip` after `.ok()` hand the lost error on, so a later `ok_or` keeps it.
- Bounds for the results: a retry in a loop that ends in `Err(…)`, an import under another name.

## Verification

- 251 tests of the languages, the input check, the tools check, the file access, the marks and the skills passed;
  `just lint` clean; the samples of reviews 15 and 16 give the expected lines.
- The new build linted 924 files of the Cargo cache in 4 seconds with the same number of findings as before.

## Blockers

None.

## Next action

Seventeenth review of the whole branch by a new agent; then results, archive, pin and merge. Then RIG-234, RIG-207.
