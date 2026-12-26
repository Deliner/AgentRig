# State

## Focus

RIG-250, card `Ledger/Plan/RIG-250.md`: `lint` accepts `pub(super)` that a macro call passes beside the crate root.
VAC: the answer to the second comparison of the scenarios; the program does not change.

## Workspace

Branch: feature/RIG-250-accept-pub-super-in-macros
Revision: bc29fc34, the repair after the first review, plus this commit.
Programs for comparison: `.tmp/RIG-250/before/agentrig` and `.tmp/RIG-250/after/agentrig`.

## Progress

- The second review, of bc29fc34, found no error. Its guesses go to `results/review.md`.
- The second comparison: all four scenarios are held, but two calls of one macro have one line in the output, so the
  test did not show which one was refused. The invariant is cancelled; I061 promises what the output shows, and in its
  test every item has a line of its own.
- The test of a source that denies the lint itself now also holds the refusal of `pub(crate)`.

## Verification

`just test tests::clippy`: 24 passed; `just lint` found nothing. The gate of this commit is still to run.

## Blockers

None for this card. RIG-252 waits for the user's word on the text of its card.

## Next action

Commit, then a third review of the whole branch and a third comparison, each by a new agent; after them the results,
the archive, the pin and the merge.
