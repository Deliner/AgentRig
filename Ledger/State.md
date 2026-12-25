# State

## Focus

RIG-239, VAC 15: repair the four findings of the thirteenth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: d2f9f07abba97d511160bcb1b2218a4be2da0036 before this VAC

## Progress

- A file handle is followed only through the parts of an expression that hand it on (new `file_calls/handed_on.rs`); a
  struct, a block or a chain that merely opens a file is no file.
- A fallback that acts through `?` before `Ok(())` is clean; so is an option whose `is_some()` `assert!` or `ensure!`
  demands.
- A path literal that goes through a symlink names the project file it leads to.
- Skills `handle-discarded` and `handle-error` and the gate README name these bounds.

## Verification

- 46 tests of the rules, the input check, the source parsers and the skills passed; `just lint` clean; the samples of
  review 13 give the expected lines.
- The new build linted 924 files of the Cargo cache in 4 seconds with the same number of findings as before.

## Blockers

None.

## Next action

Fourteenth review of the whole branch by a new agent; then results, archive, pin and merge. After that RIG-234, RIG-207.
