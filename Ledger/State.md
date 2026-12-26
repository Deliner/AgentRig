# State

## Focus

RIG-251: pin the revision whose skill `clarify-structure` sends to `narrow-visibility`.
Set of the user, in ascending order: RIG-251, RIG-252, RIG-254. The user chose to correct the text of RIG-252; the
corrected text is in `.tmp/RIG-252/RIG-252.md`, shown in chat, and is saved to the card after the user confirms it.

## Workspace

Branch: feature/RIG-251-send-visibility-to-narrow-visibility
Revision: 6e6637360d24446510b2a6c302c2c3831f67a985

## Progress

The card is archived in 6e663736. `just propose-pin HEAD` wrote that revision to `tooling/distribution/stable.txt`.

## Verification

The gate passed on d73b71c0 and 6e663736. A new agent reviewed d73b71c0: no findings.

## Blockers

None for this card. RIG-252 waits for the user's yes; without it RIG-254 goes next.

## Next action

`just feature-merge`, report, compaction, then the next card of the set.
