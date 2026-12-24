# State

## Focus

RIG-242: the drafts are cleaned up with the user, and edit-backlog requires Given / When / Then of a draft.

## Workspace

Branch: feature/RIG-242-drafts-cleanup
Revision: 451630baf6a0d6887048231f4bd425beb5c46830

## Progress

- RIG-126, RIG-140 and RIG-219 are deleted on the user's word.
- RIG-211, RIG-213, RIG-215 and RIG-221 are rewritten; RIG-241 took the framework idea from RIG-215, and RIG-139,
  RIG-141 and RIG-212 took other ideas from it.
- edit-backlog asks a draft to have the form of an agreed card.

## Verification

- `just check --only ledger` passed on the cards; `just candidate lint` passed after the skill edit.

## Blockers

None.

## Next action

Ask the user about the open question of RIG-213, then `just propose-pin HEAD`, because the skill in Project changed.
