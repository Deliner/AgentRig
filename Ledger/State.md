# State

## Focus

RIG-250, card `Ledger/Archive/RIG-250/RIG-250.md`: `lint` accepts `pub(super)` that a macro call passes beside the
crate root. VAC: the archive of the card with its acceptance and the answer of the review.

## Workspace

Branch: feature/RIG-250-accept-pub-super-in-macros
Revision: 701a5829, the reviewed head, plus this commit.

## Progress

- Both criteria carry `Invariant: I063`; the card has its section Defect.
- `results/acceptance.md`: the evidence, the decisions of the agent and what is worth knowing.
- `results/review.md`: five reviews of the whole branch; the last one, at 701a5829, has no finding.

## Verification

The fifth comparison names no scenario without a check. `just ledger archive RIG-250` passed the ledger check. The gate
of this commit is still to run.

## Blockers

None for this card. RIG-252 waits for the user's word on the text of its card.

## Next action

Commit, `just propose-pin HEAD`, commit of the pin, `just feature-merge`, the report; then RIG-251 and RIG-254.
