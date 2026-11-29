# State

## Focus

RIG-210, final VAC: pin runtime 5d735fd, translate the Backlog cards into the card sections (AC6), record the
acceptance and move the card from Plan/ to Archive/.

## Workspace

Branch: feature/RIG-210-card-sections
Revision: 5d735fda3dfd1b904765ee661f396f9bc0801ef8

## Progress

- tooling/distribution/stable.txt names 5d735fda3dfd1b904765ee661f396f9bc0801ef8, written by `just propose-pin HEAD`
  under the user's consent.
- The twelve Backlog cards use Goal, Criteria, Out of scope and Open with unchanged words.
- Ledger/Plan/RIG-210 moved unchanged to Ledger/Archive/RIG-210; results/acceptance.md marks AC1–AC7 met and
  results/delivery.md records the delivery; the D245 card link points to Archive/.

## Verification

- `just test project_memory::tests::cards`: 11 passed.
- `just check --only memory` on runtime 5d735fd after the move and the D245 link: PASS [memory].

## Blockers

None.

## Next action

Commit this VAC, then run `just feature-merge` and retain the branch.
