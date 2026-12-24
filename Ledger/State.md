# State

## Focus

RIG-237, VAC 4: repair what the third review of the branch found. Selected after it: RIG-238, 211, 212, 239, 234, 207.

## Workspace

Branch: feature/RIG-237-branch-review. Revision: a215df52d6769c6eb885f6050c256892810e463d, forked at 773e3f9.
Trial programs and the reviewers' scripts: .tmp/RIG-237/ (before, after, review, review2, review3). Not in Git.

## Progress

- The third review read a215df5 and proved that feature-merge checked the answer only before its own rebase, which drops
  a change made inside a merge commit of the branch; the base then received code nobody read.
- Repaired: integrate checks the answer again after the rebase and before the gate.

## Verification

- The new test merged before the repair (exit 0) and is refused after it. `just test -- git::tests::review
  git::tests::integration` 23 passed; `just lint` exit 0.

## Blockers

- AGENTS.md and CLAUDE.md do not name the draft of an old error found by a review; closed files, waits for the user.

## Next action

Fourth review by a new agent at the new commit; then results/, archive, pin and merge.
