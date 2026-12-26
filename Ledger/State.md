# State

## Focus

RIG-247, thirteenth VAC: delivery of the card with its results, review and Defect. Next in the selected set: RIG-248,
249, 250, 251, 252, 254, in this order, without questions between cards (mode master).

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones
Revision: 71deb1748a91453963d7eaafab43d5d561390cc3 (before this commit)

## Progress

- The twelfth review read the whole branch at 71deb174 and found no error in its code.
- It corrected the condition of draft RIG-260 (a file staged but not committed) and proved an older error of `init`
  without `--language rust`: draft RIG-261. Draft RIG-259 now says that `just lint` passes without the hidden directory.
- The card lies in Archive/RIG-247 with results/acceptance.md, results/review.md, I049 under AC1, I050 under AC2 and
  the section Defect.

## Verification

- Both findings of the review were repeated here with its scripts, on the program before and after the branch.
- The tests of I049 and I050 did not change since the scenarios were compared with them at adeb3240.
- This commit changes only the memory directory, so the review stays valid.

## Blockers

None.

## Next action

Commit, `just propose-pin HEAD`, commit the pin, `just feature-merge`, report to the user, compact, then start RIG-248.
