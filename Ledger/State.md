# State

## Focus

RIG-242: RIG-213 records that the card of small work goes to the archive straight from Drafts.

## Workspace

Branch: feature/RIG-242-drafts-cleanup
Revision: d6fb6b6

## Progress

- The cleanup of the drafts and the skill edit are committed in d6fb6b6.
- The user chose the straight way to the archive; RIG-213 has it as AC6 and has no open question.

## Verification

- The commit gate passed on d6fb6b6. `just check --only ledger` is run on this change before the commit.

## Blockers

None.

## Next action

`just propose-pin HEAD`, because the skill in Project changed, then `just feature-merge`.
