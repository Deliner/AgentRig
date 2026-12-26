# State

## Focus

RIG-250, card `Ledger/Plan/RIG-250.md`: `lint` accepts `pub(super)` that a macro call passes beside the crate root.
VAC: the answer to the fourth review; the program and the test stay as they are, only the rule they hold is reworded.

## Workspace

Branch: feature/RIG-250-accept-pub-super-in-macros
Revision: 28dff9f5, the repair after the third comparison, plus this commit.
Programs for comparison: `.tmp/RIG-250/before/agentrig` and `.tmp/RIG-250/after/agentrig`.

## Progress

- The fourth comparison, of 28dff9f5: all four scenarios are held, no check passes with a broken one.
- The fourth review found no error in the program. Its finding, repeated by `.tmp/RIG-250/review-4/words.py`: the
  invariant told when Clippy refuses, and an open nested module of a hidden file made that false.
- I063 takes its place. It says only what `lint` does with a message Clippy sent, so no layout of modules can make it
  false.

## Verification

The test is unchanged but for its mark; `just test tests::clippy` passed on it, 24 tests. The gate of this commit is
still to run.

## Blockers

None for this card. RIG-252 waits for the user's word on the text of its card.

## Next action

Commit, then a fifth review of the whole branch and a comparison with the new rule, each by a new agent; after them the
results, the archive, the pin and the merge.
