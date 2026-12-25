# State

## Focus

RIG-239, VAC 3: repair the eight findings of review 1 and the five weaker checks that comparison 1 named.

## Workspace

Branch: feature/RIG-239-inputs-errors-sync
Revision: fd7b2d6a8d99059c73693c71b61cf931325097c4

## Progress

- `silent-error`, `discarded-result`: a `?` beside the lost error, a name bound anew and an error that is only logged
  before the answer `None` no longer hide a lost read; one loss gives one finding; `process::exit` is a failure.
- `unsynced-rename`: a write in another branch or in a block that leaves the function does not count.
- `config-check`: a read imported by name is seen; only sources the check includes are read.
- I033 with its test: an unsynced rename stays only by a listed exception the user approved.
- The tests of I029, I031 and I032 check the scenarios of the card in full.

## Verification

- Tests of structural_lint, gate, project_setup, project_memory and approval; `just lint`; candidate-lint.
- Reviewer samples and the copy of tiny-wings with the new program: the expected findings and no other.

## Blockers

None.

## Next action

Second review and second comparison by new agents, then results, archive, pin and merge.
