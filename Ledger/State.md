# State

## Focus

RIG-213: pin the runtime that ties branches and commit messages to cards, and archive RIG-242 with it.

## Workspace

Branch: feature/RIG-213-commit-names
Revision: 0e7583e

## Progress

- `just propose-pin HEAD` installed 0e7583e and wrote the pin.
- RIG-242, small work done earlier, went from Drafts to Archive by the new `just ledger archive`.

## Verification

- The commit gate accepted 0e7583e; the ledger check passes after the move.

## Blockers

None.

## Next action

Run `just feature-merge`, compact, then start RIG-237 from master.
