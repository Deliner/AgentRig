# State

## Focus

RIG-237, VAC 2: repair what the first review of the branch found. Selected after it: RIG-238, 211, 212, 239, 234, 207.

## Workspace

Branch: feature/RIG-237-branch-review. Revision: 6d9d15a3bd6c65195331a53ebb08431a1a1ed703, forked at 773e3f9.
Trial programs and the reviewer's scripts: .tmp/RIG-237/ (before, after, review). Not in Git.

## Progress

- The first review read 6d9d15a and proved four errors of this branch and one lost README promise.
- Repaired: one verdict before and after a rebase (D295, a replay by git merge-tree); an unknown commit
  beside a valid answer no longer refuses it; Markdown in agent directories and the local and override instruction
  files need a review; the README names the ignored keep files again.
- Kept as a recorded limit: after a rebase only a clone that holds the reviewed commit accepts the answer (D295).

## Verification

- Three tests of git/tests/review.rs failed before the repair (rebase over the same file, unknown commit, instructions).
- After it: `just test -- git::tests::review readme skills bundle independent_layout` 19 passed; `just lint` exit 0.

## Blockers

- AGENTS.md and CLAUDE.md say that a card is saved only on the user's word and do not name the draft of an old error.
  Both files are closed to agents: the change waits for the user's approval and does not hold the branch.

## Next action

Second review by a new agent of the whole branch at the new commit; then results/, archive, pin and merge.
