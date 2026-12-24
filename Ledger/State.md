# State

## Focus

RIG-237, VAC 6: make the instructions agree on what a review saves and when it stays valid. Then: RIG-238, 211, 212,
239, 234, 207.

## Workspace

Branch: feature/RIG-237-branch-review. Revision: 9d3b5c08aad86900ea0cac249784a193326e38f8, forked at 773e3f9.
Trial programs and the reviewers' scripts: .tmp/RIG-237/ (before, after, review to review5). Not in Git.

## Progress

- The fifth review read 9d3b5c0 and found no error in the merge code. Its one finding: the skill asked for another
  review after a conflict settled by hand in a document or the pin, which the rig accepts. The skill is corrected and
  a test holds it.
- AGENTS.md and CLAUDE.md now name the draft of an older error that a branch review proves; the user approved the text.

## Verification

- `just test -- git::tests::review skills` 19 passed and `just lint` exit 0 before AGENTS.md and CLAUDE.md changed.
- Both files are equal, 70 nonblank lines, at most 120 wide.

## Blockers

None.

## Next action

Have a new agent review the new commit; then results/, archive, pin and merge.
