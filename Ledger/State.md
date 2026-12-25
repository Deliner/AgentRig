# State

## Focus

RIG-239, VAC 16: repair the six findings of the fourteenth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: b74722729c7132a441dc0839d50d91fe016c88b5 before this VAC

## Progress

- A path literal that cannot be resolved, such as a symlink cycle, names no project file; the gate no longer stops.
- A fallback before `Ok(…)` is clean only when it changes a file through `?` on every path to that `Ok(…)`; `assert!`
  and `ensure!` count only when `is_some()` is all they demand.
- `is_ok_and`, `is_some_and` and `is_none_or` of a read are judged by the failed side, like `is_ok`.
- A parameter such as `&RwLock<File>` is no file; a handle opened in several branches is compared with every path.
- New test file `tests/errors/file_answer.rs`; skills `handle-discarded` and `handle-error` name these bounds.

## Verification

- 49 tests of the rules, the input check, the source parsers and the skills passed; `just lint` clean; the samples of
  reviews 12 to 14 give the expected lines.
- The new build linted 924 files of the Cargo cache in 4 seconds with the same number of findings as before.

## Blockers

None.

## Next action

Fifteenth review of the whole branch by a new agent; then results, archive, pin and merge. After that RIG-234, RIG-207.
