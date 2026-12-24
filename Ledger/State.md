# State

## Focus

RIG-237, VAC 3: repair what the second review of the branch found. Selected after it: RIG-238, 211, 212, 239, 234, 207.

## Workspace

Branch: feature/RIG-237-branch-review. Revision: 11a686b8fc3f61d203cc5c9002ca8354b18f0183, forked at 773e3f9.
Trial programs and the reviewers' scripts: .tmp/RIG-237/ (before, after, review, review2). Not in Git.

## Progress

- The second review read 11a686b and proved that a hand-settled conflict of a deleted or binary file passed with the old
  answer. Repaired: conflicting paths come from Git's own list (D296).
- It also proved that a branch whose commits rebase cleanly while its end conflicts with the base needs another review
  after a failed gate. The refusal is safe; the skill and D296 now promise no more than that.
- Both README files name Git 2.38, the first with `merge-tree --write-tree`.

## Verification

- The binary conflict test failed before the repair. After it: `just test -- git::tests::review skills bundle readme`
  18 passed; `just lint` exit 0; the reviewer's `conflict.sh deleted` is refused with code 2 instead of merging.

## Blockers

- AGENTS.md and CLAUDE.md do not name the draft of an old error found by a review; closed files, waits for the user.

## Next action

Third review by a new agent at the new commit; then results/, archive, pin and merge.
