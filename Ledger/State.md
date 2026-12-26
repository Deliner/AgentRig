# State

## Focus

RIG-250, card `Ledger/Plan/RIG-250.md`: `lint` accepts `pub(super)` that a macro call passes beside the crate root.
VAC: the answer to the first review and the first comparison of the scenarios; the program does not change.

## Workspace

Branch: feature/RIG-250-accept-pub-super-in-macros
Revision: d69333f8, the change of the program, plus this commit.
Programs for comparison: `.tmp/RIG-250/before/agentrig` and `.tmp/RIG-250/after/agentrig`.

## Progress

- The review of d69333f8 found no error in the code. Its one finding: the predicate of the new invariant was wider than
  the behavior, because it left out that the module must not be visible outside the crate. It is cancelled, I060 states
  it with that condition.
- The oracle now compares the place of each finding, has a function beside the constants and a file where every call
  passes `pub(crate)`.
- A new test of D302: the macro stands in the crate root, the calls in another file. Before the branch the whole Clippy
  run failed there.

## Verification

`just test tests::clippy`: 24 passed. On the code of the branch point both macro tests fail
(`.tmp/RIG-250/on_old_code.py`). The gate of this commit is still to run.

## Blockers

None for this card. RIG-252 waits for the user's word on the text of its card.

## Next action

Commit, then a second review of the whole branch and a second comparison, each by a new agent; after them the results,
the archive, the pin and the merge.
