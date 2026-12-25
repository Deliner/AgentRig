# State

## Focus

RIG-239, VAC 14: repair the two findings of the twelfth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: efff122ecb22388ee1d2b829b0eb919025309403 before this VAC

## Progress

- `lint` no longer overflows its stack on `if let Some(file) = file`: a condition binds only names that stand after it.
- Among several bindings of one name in one condition the last one counts.

## Verification

- 44 tests of the rules, the input check, the source parsers and the skills passed; `just lint` and candidate-lint
  clean; the samples of review 12 give the expected lines.
- The new build linted 924 files of the Cargo cache that touch files, in 4 seconds and without a crash; its findings of
  `silent-error`, `discarded-result` and `stale-check` were read and hold by the rules (`.tmp/RIG-239/real/real.py`).

## Blockers

None.

## Next action

Thirteenth review of the whole branch by a new agent; then results, archive, pin and merge. After that RIG-234, RIG-207.
