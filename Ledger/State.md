# State

## Focus

RIG-218: close the card. VAC: pin the runtime with `ledger`, add its recipe, move the 13 old Backlog cards to Drafts,
record acceptance and archive the card.

## Workspace

Branch: feature/RIG-218-ledger-commands
Revision: 063e47d

## Progress

The runtime at 063e47d is pinned and installed. `just sync` added the recipe, the temporary rig difference is gone,
the cards are moved and RIG-218 is in Archive with its acceptance.

## Verification

The branch gate passed at 063e47d, 739 tests included; `just ledger archive RIG-218` showed PASS of the ledger check.
This commit's content is checked by its own gate.

## Blockers

None.

## Next action

Commit, then `just feature-merge` and the final report.
