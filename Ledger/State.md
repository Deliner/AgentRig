# State

## Focus

RIG-227: one Ledger check named `ledger`; `memory-check` and the kind `memory` are removed (D278).

## Workspace

Branch: feature/RIG-227-ledger-check
Revision: 888db78

## Progress

Implementation, D278 and the archived card with its acceptance are in this commit.

## Verification

`just test`: 715 passed. `just check --only ledger`: PASS; `--only memory`: unknown check.

## Blockers

None.

## Next action

Add the missing space after "Summary rule:" in the merge requirement, propose-pin HEAD, commit the pin, merge.
