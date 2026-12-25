# State

## Focus

RIG-239, VAC 4: repair the seven findings of review 2 and the weaker checks that comparison 2 named.

## Workspace

Branch: feature/RIG-239-inputs-errors-sync
Revision: a5e48a163723a73d499b58034cde6073a7a28c9f

## Progress

- `silent-error`, `discarded-result`: `NotFound` left to the last arm is clean; `.err()` and `.or(..)` that lose the
  error are findings; a verdict about another call no longer hides a read; a name in a `static` is followed.
- `unsynced-rename`: a write in the condition before `else` counts; a sync on a path that misses the rename does not.
- `doctor` reports a `.codex/config.toml` that is not text as changed and goes on.
- I034 and I035 replace two rules of this branch and name who checks the list, the reason and the approval; the tests of
  I031 and I035 cover it.

## Verification

- Tests of structural_lint, doctor, project_memory and I035; `just lint`; candidate-lint; ledger.
- Samples of both reviews with the new program: the expected findings and no other.

## Blockers

None.

## Next action

Third review and third comparison by new agents, then results, archive, pin and merge.
