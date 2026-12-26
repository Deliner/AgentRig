# State

## Focus

RIG-250, card `Ledger/Plan/RIG-250.md`: `lint` accepts `pub(super)` that a macro call passes beside the crate root.
VAC: the answer to the third comparison of the scenarios; the program does not change.

## Workspace

Branch: feature/RIG-250-accept-pub-super-in-macros
Revision: 6ee9672d, the repair after the second comparison, plus this commit.
Programs for comparison: `.tmp/RIG-250/before/agentrig` and `.tmp/RIG-250/after/agentrig`.

## Progress

- The third review, of 6ee9672d, found no error. Its guesses go to `results/review.md`.
- The third comparison: all four scenarios are held, but each accepted macro item had a second `pub(super)` in its
  file. Two cases now hold it as the only one.
- The invariant is cancelled for I062, which speaks of files outside test code and of the items the test holds, and
  leaves out the claim about other items of the file.

## Verification

`just test tests::clippy`: 24 passed; `just lint` found nothing. The gate of this commit is still to run.

## Blockers

None for this card. RIG-252 waits for the user's word on the text of its card.

## Next action

Commit, then a fourth review of the whole branch and a fourth comparison, each by a new agent; after them the results,
the archive, the pin and the merge.
