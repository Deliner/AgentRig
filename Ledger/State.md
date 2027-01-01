# State

## Focus

RIG-264: delete the fifteen drafts that RIG-252 fulfilled, on the word of the user.

## Workspace

Branch: feature/RIG-264-delete-fulfilled-drafts
Revision: 16ca112b

## Progress

Deleted RIG-264, 267, 269, 270, 271, 273, 275, 276, 278, 279, 280, 282, 283, 285 and 286.
RIG-274, 277 and 284 name RIG-252 where they named a deleted draft.

## Verification

The scenarios of every deleted draft were run again on f57598d2 and agree with rustc.

## Blockers

None.

## Next action

Merge with `just feature-merge`; the user then moves master on the Mac and pushes.
