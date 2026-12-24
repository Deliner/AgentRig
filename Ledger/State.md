# State

## Focus

RIG-237, VAC 5: say in the review skill where a rebase may still need another review. Then: RIG-238, 211, 212, 239, 234,
207.

## Workspace

Branch: feature/RIG-237-branch-review. Revision: 13e02dc4b58cb3656a635d7a6062a98473ebfc04, forked at 773e3f9.
Trial programs and the reviewers' scripts: .tmp/RIG-237/ (before, after, review to review4). Not in Git.

## Progress

- The fourth review read 13e02dc and confirmed the check after the rebase. Its one finding: with a merge driver such as
  merge=union the rebase and the replay order the lines differently, so a fresh answer is refused.
- Kept in the code: the refusal is safe, while the other order of the sides would accept a branch whose driver dropped a
  reviewed change. The skill now names this case.

## Verification

- The reviewer's scripts of the third and fourth review ran on the program of 13e02dc; only the skill text changes here.

## Blockers

- AGENTS.md and CLAUDE.md do not name the draft of an old error found by a review; closed files, waits for the user.

## Next action

Have a new agent review the new commit; then results/, archive, pin and merge.
