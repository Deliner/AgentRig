# State

## Focus

RIG-251: the skill `clarify-structure` sends to `narrow-visibility` for the visibility of a moved item.
Set of the user, in ascending order: RIG-251, then RIG-254. RIG-252 waits for the user's word on its text.

## Workspace

Branch: feature/RIG-251-send-visibility-to-narrow-visibility
Revision: c54fe8b5aa6d59ec2f60782206419d560c2713e7

## Progress

The Constraints section no longer gives `pub(super)` to `pub(crate)` as the example. Changing the visibility of a
moved item stays allowed. No other text of the project repeats the old sentence.

## Verification

AC1 is `Check: manual`: the section was read after the edit. `just lint` ran on this content.

## Blockers

None for this card.

## Next action

Commit, have a new agent review the branch, write the results, archive the card, pin the revision, merge.
