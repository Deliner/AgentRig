# State

## Focus

RIG-237: a new agent reviews a branch before it is merged. First of the seven cards left of the selected ten;
after it 238, 211, 212, 239, 234 and 207 in this order.

## Workspace

Branch: feature/RIG-237-branch-review, started from 773e3f9.

## Progress

- `change_delivery/review/answer.rs` refuses `feature-merge` without a covering `Reviewed:` line (D294).
- Skill review-branch, with execute-plan-feature, edit-backlog, the README and the consumer AGENTS.md in step.
- Merge tests give an answer through `reviewed` of `Project/tests/mod.rs`; tests of the cleanup form a group.

## Verification

- `just test` on git, gate, runtime and layout tests: 152 passed, 4 failed; the four were repaired and pass.
- `just lint` passes. The regrouped files are first compiled and tested by the gate of this commit.

## Blockers

AGENTS.md and CLAUDE.md say a card is saved only on the user's word and do not name the draft of an old error;
they are closed to the agent, so the sentence is named in the final report.

## Next action

Have a new agent review the branch by review-branch, settle its findings, keep the answer, archive the card,
pin the runtime and merge.
