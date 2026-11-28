# State

## Focus

RIG-209 (Ledger/Archive/RIG-209/RIG-209.md), final VAC: the acceptance record and the archive move. The record in
Ledger/Archive/RIG-209/results/acceptance.md finds AC1–AC9 met; the card moves unchanged from Plan/ to Archive/, and
D242 links it there.

## Workspace

Branch: feature/RIG-209-one-card-per-task
Revision: 55fb324fa32b8d7a3ee44b11045bab03e6071979
Changed: Ledger/Plan/RIG-209/ moved to Ledger/Archive/RIG-209/ with results/acceptance.md added; the card link of D242
in Ledger/Decisions.md.

## Progress

- 55fb324 makes a refused `init` create nothing, the AC1 violation that acceptance found; its gate passed and it is
  pushed.
- `just propose-pin HEAD` prepared the pin of 55fb324 without installing it, since the consent record names P203, P205
  and P206, none of which lies in Plan/.
- This VAC records the acceptance and archives the card.

## Verification

- `just check --only memory` passes on the moved card under the installed 15ec766, and `just run lint` passes.
- The gate of 55fb324 passed `memory` and 652 tests; the acceptance record cites the tests and live runs of each
  criterion.

## Blockers

- The pin of 55fb324 waits for the user's `! just approve`, which installs and pins it; tooling/distribution/stable.txt
  is then committed with State before `just feature-merge`.
- RIG-140 waits for the user's AC2 decision (Ledger/Plan/RIG-140/results/delivery.md).

## Next action

Commit this VAC; after the user's `! just approve`, commit the pin, run `just feature-merge` and start RIG-210.
