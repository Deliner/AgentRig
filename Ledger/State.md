# State

## Focus

RIG-250, card `Ledger/Plan/RIG-250.md`: `lint` accepts `pub(super)` that a macro call passes beside the crate root.
VAC: both criteria, the change of the program and invariant I059.

## Workspace

Branch: feature/RIG-250-accept-pub-super-in-macros
Revision: aaeb478, the merge of RIG-249, plus this commit.
Programs for comparison: `.tmp/RIG-250/before/agentrig` and `.tmp/RIG-250/after/agentrig`.

## Progress

- `Project/structural_lint/clippy/contradictions.rs`: the enum `Contradiction` names the two rules of D302 that may
  contradict the rig; the text of the visibility must equal `pub(super)`.
- `Project/structural_lint/clippy/messages.rs`: for the visibility the place is the span Clippy offers to replace, which
  is the visibility itself, also in a macro call; before it was the primary span, which begins in the macro body.
- Two new tests in `Project/structural_lint/tests/clippy.rs`: the oracle of I059, and a test of D302 for a source that
  denies the lint itself, whose message has one more span.

## Verification

The macro test failed on the old code by `clippy::redundant_pub_crate` for `pub(super)` and passes now;
`just test tests::clippy`: 23 passed. The gate of this commit is still to run.

## Blockers

None for this card. RIG-252 waits for the user's word on the text of its card.

## Next action

Commit, then a review of the branch by a new agent and the comparison of the scenarios with the tests; after them the
results, the archive, the pin and the merge.
